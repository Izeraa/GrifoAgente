//! Liga o front end ao Yoagent.
//!
//! A cada mensagem o Rust monta um agente novo, aponta para o Llamafile
//! (`ModelConfig::local`), devolve ao agente o histórico enviado pelo
//! navegador e transmite a resposta aos poucos (Server-Sent Events).
//!
//! Ferramentas: o modelo pede uma ferramenta escrevendo um objeto JSON no
//! próprio texto (`{"name": "...", "arguments": {...}}`). O Rust reconhece o
//! pedido, executa a ferramenta do Yoagent (presa na pasta autorizada) e
//! devolve o resultado ao modelo. Assim funciona em qualquer Llamafile, sem
//! depender de `--jinja` ou de chamada de ferramentas nativa no servidor.
//!
//! As ferramentas ficam presas na pasta autorizada (`PathSandbox`). A
//! ferramenta `bash` do Yoagent NÃO é usada de propósito: ela roda comandos
//! livres no seu computador.

use axum::{
    extract::State,
    http::StatusCode,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use tokio::sync::mpsc;
use tokio_stream::{wrappers::UnboundedReceiverStream, StreamExt};

use yoagent::provider::ModelConfig;
use yoagent::tools::{EditFileTool, ListFilesTool, ReadFileTool, SearchTool, WriteFileTool};
use yoagent::{
    Agent, AgentEvent, AgentMessage, AgentTool, Content, Message, StopReason, StreamDelta,
    ToolContext, Usage,
};

use crate::config::AgentConfig;
use crate::server::SharedConfig;

/// Janela de contexto que o Yoagent assume para o modelo. Ajuste para o
/// valor com que o Llamafile foi iniciado (opção -c / --ctx-size).
const CONTEXT_TOKENS: u32 = 8192;

/// Limite de tokens por resposta.
const MAX_OUTPUT_TOKENS: u32 = 1024;

/// Quantas vezes seguidas o modelo pode pedir ferramentas em um mesmo pedido.
const MAX_TOOL_ROUNDS: usize = 6;

/// Segundos sem receber nada do modelo antes de desistir da resposta.
/// (O celular pode demorar para processar o prompt, por isso não é curto.)
const IDLE_TIMEOUT_SECS: u64 = 120;

/// Tamanho máximo do resultado de uma ferramenta devolvido ao modelo.
const MAX_TOOL_CHARS: usize = 6000;

#[derive(Debug, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    /// Conversa inteira; a última mensagem precisa ser do usuário.
    pub messages: Vec<ChatMessage>,
    /// Liga as ferramentas de leitura (list_files, read_file, search).
    #[serde(default)]
    pub tools: bool,
    /// Liga também write_file e edit_file.
    #[serde(default)]
    pub write: bool,
}

fn json_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "success": false, "message": message }))).into_response()
}

fn build_tools(folder: &str, write: bool) -> Vec<Box<dyn AgentTool>> {
    let allowed = vec![folder.to_string()];

    let mut tools: Vec<Box<dyn AgentTool>> = vec![
        Box::new(ListFilesTool::default().with_allowed_paths(allowed.clone())),
        Box::new(
            ReadFileTool::default().with_allowed_paths(allowed.clone()),
        ),
        Box::new(
            SearchTool::default()
                .with_root(folder.to_string())
                .with_allowed_paths(allowed.clone()),
        ),
    ];

    if write {
        tools.push(Box::new(
            WriteFileTool::new().with_allowed_paths(allowed.clone()),
        ));
        tools.push(Box::new(EditFileTool::new().with_allowed_paths(allowed)));
    }

    tools
}

/// Nomes dos parâmetros de uma ferramenta, tirados do JSON Schema.
fn describe_params(schema: &Value) -> String {
    schema
        .get("properties")
        .and_then(|p| p.as_object())
        .map(|props| props.keys().cloned().collect::<Vec<_>>().join(", "))
        .unwrap_or_default()
}

fn system_prompt(folder: &str, tools: &[Box<dyn AgentTool>]) -> String {
    let mut prompt = format!(
        "Você é o Grifo Agente, um assistente prestativo. Responda sempre em português do Brasil, \
         de forma clara e direta. A pasta de trabalho autorizada é: {folder}"
    );

    if !tools.is_empty() {
        prompt.push_str(
            "\n\nVocê pode usar ferramentas. Para usar uma, responda SOMENTE com um objeto JSON \
             neste formato, sem nenhum outro texto:\n\
             {\"name\": \"nome_da_ferramenta\", \"arguments\": {\"parametro\": \"valor\"}}\n\
             Ferramentas disponíveis:\n",
        );
        for tool in tools {
            prompt.push_str(&format!(
                "- {}({}): {}\n",
                tool.name(),
                describe_params(&tool.parameters_schema()),
                tool.description()
            ));
        }
        prompt.push_str(&format!(
            "Use SEMPRE caminhos absolutos que comecem com {folder}. Você só enxerga essa pasta. \
             Depois de receber o resultado de uma ferramenta, responda ao usuário normalmente, \
             em português e sem JSON."
        ));
    }
    prompt
}

/// Procura no texto do modelo um pedido de ferramenta conhecido.
fn parse_tool_call(text: &str, known: &[String]) -> Option<(String, Value)> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    // O pedido tem que ser (quase) tudo o que o modelo escreveu
    if text[..start].chars().count() > 40 {
        return None;
    }

    let value: Value = serde_json::from_str(&text[start..=end]).ok()?;
    let name = value.get("name")?.as_str()?.to_string();
    if !known.contains(&name) {
        return None;
    }

    let mut args = value
        .get("arguments")
        .or_else(|| value.get("parameters"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    if let Some(raw) = args.as_str() {
        args = serde_json::from_str(raw).unwrap_or_else(|_| json!({}));
    }
    Some((name, args))
}

/// Executa uma ferramenta do Yoagent. Devolve (texto, deu_erro).
async fn run_tool(tools: &[Box<dyn AgentTool>], name: &str, args: Value) -> (String, bool) {
    let Some(tool) = tools.iter().find(|t| t.name() == name) else {
        return ("Ferramenta desconhecida.".to_string(), true);
    };

    match tool.execute(args, ToolContext::new("call", name)).await {
        Ok(result) => {
            let text = result
                .content
                .iter()
                .filter_map(|part| match part {
                    Content::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");

            let clipped: String = text.chars().take(MAX_TOOL_CHARS).collect();
            if clipped.len() < text.len() {
                (format!("{clipped}\n[resultado cortado]"), false)
            } else {
                (clipped, false)
            }
        }
        Err(error) => (format!("Erro: {error}"), true),
    }
}

/// Resumo curto do argumento principal de uma ferramenta, para mostrar na tela.
fn tool_detail(args: &Value) -> String {
    for key in ["path", "pattern", "command"] {
        if let Some(text) = args.get(key).and_then(|v| v.as_str()) {
            return text.chars().take(120).collect();
        }
    }
    String::new()
}

pub async fn chat(
    State(state): State<SharedConfig>,
    Json(input): Json<ChatRequest>,
) -> Response {
    let config: AgentConfig = match state.read().await.clone() {
        Some(config) => config,
        None => {
            return json_error(
                StatusCode::BAD_REQUEST,
                "Salve as configurações antes de conversar.",
            )
        }
    };

    // Separa a última mensagem (o prompt) do histórico anterior
    let mut messages = input.messages;
    let last = match messages.pop() {
        Some(last) if last.role == "user" && !last.content.trim().is_empty() => last,
        _ => {
            return json_error(
                StatusCode::BAD_REQUEST,
                "A última mensagem precisa ser do usuário.",
            )
        }
    };

    let history: Vec<AgentMessage> = messages
        .into_iter()
        .filter(|m| !m.content.trim().is_empty())
        .map(|m| {
            if m.role == "user" {
                AgentMessage::Llm(Message::user(m.content))
            } else {
                AgentMessage::Llm(Message::assistant(
                    vec![Content::Text { text: m.content }],
                    StopReason::Stop,
                    "local",
                    "local",
                    Usage::default(),
                ))
            }
        })
        .collect();

    // Llamafile fala o protocolo OpenAI; o endereço já termina em /v1
    let mut model = ModelConfig::local(config.base_url.clone(), config.model_id());
    model.context_window = CONTEXT_TOKENS;
    model.max_tokens = MAX_OUTPUT_TOKENS;

    let use_tools = input.tools || input.write;
    let write = input.write;
    let folder = config.agent_folder.clone();
    let api_key = config.api_key_or_dummy();

    let (tx, rx) = mpsc::unbounded_channel::<String>();

    tokio::spawn(async move {
        let send = |value: Value| tx.send(value.to_string()).is_ok();

        // As ferramentas ficam comigo (não são dadas ao Agent): o modelo as
        // pede por texto e eu as executo, presas na pasta autorizada.
        let tools = if use_tools {
            build_tools(&folder, write)
        } else {
            Vec::new()
        };
        let known: Vec<String> = tools.iter().map(|t| t.name().to_string()).collect();

        let mut agent = Agent::from_config(model)
            // Llamafile/Ollama ignoram a chave, mas o Yoagent não gosta de chave vazia
            .with_api_key(api_key)
            .with_system_prompt(system_prompt(&folder, &tools))
            .with_messages(history);

        let mut next_prompt = last.content;
        let mut got_text = false;
        let mut last_error: Option<String> = None;

        for round in 0..=MAX_TOOL_ROUNDS {
            let mut events = agent.prompt(next_prompt.clone()).await;

            let mut turn = String::new();
            let mut sent_len = 0usize; // bytes de `turn` já enviados à tela
            let mut decided = false;
            let mut streaming = false;
            last_error = None;

            let mut stalled = false;

            loop {
                // Se o modelo ficar mudo por tempo demais, encerra em vez de travar a tela
                let event = match tokio::time::timeout(
                    std::time::Duration::from_secs(IDLE_TIMEOUT_SECS),
                    events.recv(),
                )
                .await
                {
                    Ok(Some(event)) => event,
                    Ok(None) => break,
                    Err(_) => {
                        stalled = true;
                        break;
                    }
                };

                match event {
                    AgentEvent::MessageUpdate {
                        delta: StreamDelta::Text { delta },
                        ..
                    } => {
                        turn.push_str(&delta);

                        // Se a resposta começa com { ou ``` ou <, pode ser um pedido de
                        // ferramenta: segura o texto até o fim para não mostrar o JSON.
                        if !decided {
                            if let Some(first) = turn.trim_start().chars().next() {
                                decided = true;
                                streaming = !(use_tools && matches!(first, '{' | '`' | '<'));
                            }
                        }

                        if streaming && sent_len < turn.len() {
                            let chunk = turn[sent_len..].to_string();
                            sent_len = turn.len();
                            got_text = true;
                            if !send(json!({ "type": "text", "delta": chunk })) {
                                agent.abort();
                                return;
                            }
                        }
                    }
                    AgentEvent::MessageEnd {
                        message:
                            AgentMessage::Llm(Message::Assistant {
                                stop_reason: StopReason::Error,
                                error_message,
                                ..
                            }),
                    } => {
                        last_error = Some(
                            error_message.unwrap_or_else(|| "erro desconhecido do modelo".into()),
                        );
                    }
                    // Uma tentativa falhou e vai ser repetida: o texto parcial some
                    AgentEvent::ProviderRetry { .. } => {
                        turn.clear();
                        sent_len = 0;
                        decided = false;
                        streaming = false;
                        last_error = None;
                        got_text = false;
                        if !send(json!({ "type": "reset" })) {
                            agent.abort();
                            return;
                        }
                    }
                    AgentEvent::AgentEnd { .. } => break,
                    _ => {}
                }
            }

            if stalled {
                agent.abort();
            }
            agent.finish().await;

            if stalled {
                last_error = Some(format!(
                    "O modelo parou de responder (mais de {IDLE_TIMEOUT_SECS}s sem resposta). \
                     Verifique se o celular está com a tela ligada e na mesma rede."
                ));
                if got_text {
                    let _ = send(json!({
                        "type": "text",
                        "delta": "\n\n[A resposta foi interrompida: o modelo parou de responder.]"
                    }));
                } else if !turn.trim().is_empty() {
                    got_text = true;
                    let _ = send(json!({ "type": "text", "delta": turn }));
                }
                break;
            }

            // O modelo pediu uma ferramenta?
            let call = if use_tools {
                parse_tool_call(&turn, &known)
            } else {
                None
            };

            let wants_tool = call.is_some();

            if let Some((name, args)) = call {
                if round < MAX_TOOL_ROUNDS {
                    let detail = tool_detail(&args);
                    if !send(json!({ "type": "tool", "name": name, "detail": detail })) {
                        return;
                    }

                    let (output, failed) = run_tool(&tools, &name, args).await;

                    if !send(json!({ "type": "tool_end", "name": name, "error": failed })) {
                        return;
                    }

                    next_prompt = format!(
                        "Resultado da ferramenta {name}:\n\n{output}\n\n\
                         Use esse resultado para responder ao pedido do usuário, em português. \
                         Se precisar de outra ferramenta, peça no mesmo formato JSON."
                    );
                    continue;
                }
            }

            // Limite de rodadas atingido e o modelo ainda pedia ferramenta
            if wants_tool {
                got_text = true;
                let _ = send(json!({
                    "type": "text",
                    "delta": "Parei porque o modelo pediu ferramentas vezes demais. Tente um pedido mais específico."
                }));
                break;
            }

            // Resposta final: se ficou retida por parecer JSON, mostra agora
            if !streaming && !turn.trim().is_empty() {
                got_text = true;
                let _ = send(json!({ "type": "text", "delta": turn }));
            }
            break;
        }

        if !got_text {
            let message = last_error.unwrap_or_else(|| "O modelo não devolveu texto.".into());
            let _ = send(json!({ "type": "error", "message": message }));
        }
        let _ = send(json!({ "type": "done" }));
    });

    let stream = UnboundedReceiverStream::new(rx)
        .map(|data| Ok::<Event, Infallible>(Event::default().data(data)));

    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}
