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

use async_trait::async_trait;
use axum::{
    extract::{Extension, State},
    http::StatusCode,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;
use tokio_stream::{wrappers::UnboundedReceiverStream, StreamExt};
use yoagent::types::{ToolError, ToolResult};

use yoagent::provider::ModelConfig;
use yoagent::tools::{EditFileTool, ReadFileTool, SearchTool, WriteFileTool};
use yoagent::{
    Agent, AgentEvent, AgentMessage, AgentTool, Content, Message, StopReason, StreamDelta,
    ToolContext, Usage,
};

use crate::intelligence::config::{AgentConfig, SharedConfig};
use crate::system::config::{current_folder, SharedSystemConfig};
use crate::system::filesystem::{self, PathError};
use crate::system::git;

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
    /// guided: orientação e contexto enxutos do Grifo; free: autonomia de abordagem da IA.
    #[serde(default = "default_chat_mode")]
    pub mode: String,
    /// Conexão explicitamente associada à célula. Quando ausente, mantém o roteamento global.
    #[serde(default)]
    pub provider_id: Option<i64>,
}
fn default_chat_mode() -> String {
    "guided".to_string()
}

/// Resolve o executor do chat sem acoplar Single IA e Orquestrador.
/// Uma seleção do Orquestrador tem prioridade; a Single IA é fallback.
fn choose_chat_config(
    single: Option<AgentConfig>,
    orchestrated: Option<AgentConfig>,
) -> Result<AgentConfig, String> {
    orchestrated.or(single).ok_or_else(|| {
        "Nenhuma IA está disponível. Configure uma Single IA ou selecione uma conexão no Orquestrador.".to_string()
    })
}

fn json_error(status: StatusCode, message: &str) -> Response {
    (
        status,
        Json(json!({ "success": false, "message": message })),
    )
        .into_response()
}

struct SystemListFilesTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for SystemListFilesTool {
    fn name(&self) -> &str {
        "list_files"
    }

    fn label(&self) -> &str {
        "List Files"
    }

    fn description(&self) -> &str {
        "List files and directories. Optionally filter by glob pattern. Use to explore project structure before reading specific files."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Directory to list (default: current directory)"
                },
                "pattern": {
                    "type": "string",
                    "description": "Glob pattern to filter files, e.g. '*.rs' (optional)"
                },
                "max_depth": {
                    "type": "integer",
                    "description": "Maximum directory depth (default: 3)"
                },
                "max_results": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 1000,
                    "description": "Maximum number of paths to return (default: 200)"
                }
            }
        })
    }

    async fn execute(&self, params: Value, ctx: ToolContext) -> Result<ToolResult, ToolError> {
        if ctx.cancel.is_cancelled() {
            return Err(ToolError::Cancelled);
        }

        let path = params["path"].as_str().unwrap_or(".");
        let pattern = params["pattern"].as_str();
        let max_depth = params["max_depth"].as_u64().unwrap_or(3).min(64) as usize;
        let max_results = params["max_results"].as_u64().unwrap_or(200).clamp(1, 1000) as usize;

        let listing = filesystem::list_files(&self.root, path, pattern, max_depth, max_results)
            .map_err(|error| {
                let message = error.to_string();
                match error {
                    PathError::NotFound => ToolError::NotFound(message),
                    PathError::RootUnavailable | PathError::Io(_) => ToolError::Failed(message),
                    PathError::EmptyPath
                    | PathError::OutsideRoot
                    | PathError::NotRegularFile
                    | PathError::NotDirectory
                    | PathError::TooLarge { .. } => ToolError::InvalidArgs(message),
                }
            })?;

        let mut output = if listing.paths.is_empty() {
            format!("No files found in {}", path)
        } else if listing.truncated {
            format!(
                "{}\n\n... ({} files, showing first {})",
                listing.paths.join("\n"),
                listing.total,
                listing.paths.len()
            )
        } else {
            format!("{}\n\n({} files)", listing.paths.join("\n"), listing.total)
        };

        if !listing.warnings.is_empty() {
            output.push_str(&format!(
                "\nWarnings from filesystem listing (the listing may be incomplete):\n{}",
                listing.warnings.join("\n")
            ));
        }

        let details = json!({
            "total": listing.total,
            "truncated": listing.truncated,
            "warnings": listing.warnings
        });

        Ok(ToolResult {
            content: vec![Content::Text { text: output }],
            details,
        })
    }
}

/// Adaptador de leitura: arquivos textuais pequenos passam pelo Sistema.
/// Imagens e arquivos grandes permanecem temporariamente com o Yoagent para
/// preservar validação visual, paginação em streaming e cancelamento por blocos.
struct SystemReadFileTool {
    root: PathBuf,
    legacy: ReadFileTool,
    max_lines: usize,
}

#[async_trait]
impl AgentTool for SystemReadFileTool {
    fn name(&self) -> &str {
        "read_file"
    }

    fn label(&self) -> &str {
        "Read File"
    }

    fn description(&self) -> &str {
        "Read text files with line numbers and optional offset/limit using the System streaming reader (up to 50 MB). Images retain the Yoagent reader's specialized handling."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "File path to read"
                },
                "offset": {
                    "type": "integer",
                    "description": "Starting line number (1-indexed, optional)"
                },
                "limit": {
                    "type": "integer",
                    "description": "Maximum number of lines to return (optional)"
                }
            },
            "required": ["path"]
        })
    }

    async fn execute(&self, params: Value, ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let requested = params["path"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("missing 'path' parameter".into()))?;

        if ctx.cancel.is_cancelled() {
            return Err(ToolError::Cancelled);
        }

        let root_text = self.root.to_string_lossy();
        let resolved = filesystem::resolve_inside(&root_text, requested).map_err(|error| {
            let message = error.to_string();
            match error {
                PathError::NotFound => ToolError::NotFound(message),
                PathError::RootUnavailable | PathError::Io(_) => ToolError::Failed(message),
                PathError::EmptyPath
                | PathError::OutsideRoot
                | PathError::NotRegularFile
                | PathError::NotDirectory
                | PathError::TooLarge { .. } => ToolError::InvalidArgs(message),
            }
        })?;

        let metadata = std::fs::metadata(&resolved)
            .map_err(|error| ToolError::Failed(format!("Cannot access {requested}: {error}")))?;
        let extension = resolved
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let image_extension = matches!(
            extension.as_str(),
            "jpg"
                | "jpeg"
                | "png"
                | "webp"
                | "gif"
                | "bmp"
                | "tif"
                | "tiff"
                | "heic"
                | "heif"
                | "avif"
                | "ico"
                | "jxl"
        );

        // O Yoagent permanece apenas como caminho multimodal especializado para imagens.
        // Diretórios e outros tipos não regulares são recusados pelo próprio Sistema.
        if !metadata.is_file() {
            return Err(ToolError::InvalidArgs(format!(
                "O caminho não é um arquivo regular: {requested}"
            )));
        }
        if image_extension {
            return self.legacy.execute(params, ctx).await;
        }

        let offset = params["offset"]
            .as_u64()
            .map(|value| value.max(1) as usize)
            .unwrap_or(1);
        let limit = params["limit"]
            .as_u64()
            .map(|value| usize::try_from(value).unwrap_or(usize::MAX))
            .unwrap_or(self.max_lines);
        let cancel = ctx.cancel.clone();
        let root = self.root.clone();
        let requested = requested.to_string();

        let page = tokio::task::spawn_blocking(move || {
            filesystem::read_text_page_streaming(
                &root,
                &requested,
                offset,
                limit,
                filesystem::STREAM_READ_MAX_PAGE_BYTES,
                filesystem::STREAM_READ_MAX_LINE_BYTES,
                || cancel.is_cancelled(),
            )
        })
        .await
        .map_err(|error| ToolError::Failed(format!("Falha na tarefa de leitura: {error}")))?
        .map_err(|error| {
            if ctx.cancel.is_cancelled() {
                return ToolError::Cancelled;
            }
            let message = error.to_string();
            match error {
                PathError::NotFound => ToolError::NotFound(message),
                PathError::RootUnavailable | PathError::Io(_) => ToolError::Failed(message),
                PathError::EmptyPath
                | PathError::OutsideRoot
                | PathError::NotRegularFile
                | PathError::NotDirectory
                | PathError::TooLarge { .. } => ToolError::InvalidArgs(message),
            }
        })?;

        if ctx.cancel.is_cancelled() {
            return Err(ToolError::Cancelled);
        }

        let page_lines = if page.start_line > 0 {
            page.content.split('\n').collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let numbered = page_lines
            .iter()
            .enumerate()
            .map(|(index, line)| format!("{:>4} | {}", page.start_line + index, line))
            .collect::<Vec<_>>()
            .join("\n");
        let header = if page.total_lines == 0 {
            "[0 lines]".to_string()
        } else if page.start_line == 0 {
            format!("[No lines returned — file has {} lines]", page.total_lines)
        } else if page.truncated || page.content_truncated {
            format!(
                "[Lines {}-{} of {} — use offset/limit to read the rest]",
                page.start_line, page.end_line, page.total_lines
            )
        } else {
            format!("[{} lines]", page.total_lines)
        };
        let mut output = if numbered.is_empty() {
            header
        } else {
            format!("{header}\n{numbered}")
        };
        if page.content_truncated {
            output.push_str("\n[Page content truncated by the System byte limit]");
        }
        if page.line_truncated {
            output.push_str("\n[One or more long lines were shortened]");
        }

        Ok(ToolResult {
            content: vec![Content::Text { text: output }],
            details: json!({
                "path": page.path,
                "start_line": page.start_line,
                "end_line": page.end_line,
                "total_lines": page.total_lines,
                "truncated": page.truncated,
                "content_truncated": page.content_truncated,
                "line_truncated": page.line_truncated
            }),
        })
    }
}

fn build_tools(folder: &str, write: bool) -> Vec<Box<dyn AgentTool>> {
    let allowed = vec![folder.to_string()];
    let legacy_read_file = ReadFileTool::default().with_allowed_paths(allowed.clone());
    let max_read_lines = legacy_read_file.max_lines;

    let mut tools: Vec<Box<dyn AgentTool>> = vec![
        Box::new(SystemListFilesTool {
            root: PathBuf::from(folder),
        }),
        Box::new(SystemReadFileTool {
            root: PathBuf::from(folder),
            legacy: legacy_read_file,
            max_lines: max_read_lines,
        }),
        Box::new(
            SearchTool::default()
                .with_root(folder.to_string())
                .with_allowed_paths(allowed.clone()),
        ),
    ];

    tools.push(Box::new(ReadRangeTool {
        root: PathBuf::from(folder),
    }));
    tools.push(Box::new(GitInspectTool {
        root: PathBuf::from(folder),
    }));
    tools.push(Box::new(GitSyncTool {
        root: PathBuf::from(folder),
    }));
    tools.push(Box::new(GitHistorySearchTool {
        root: PathBuf::from(folder),
    }));
    tools.push(Box::new(GitTreeImpactTool {
        root: PathBuf::from(folder),
    }));
    tools.push(Box::new(SymbolIndexTool {
        root: PathBuf::from(folder),
    }));
    tools.push(Box::new(SymbolImpactTool {
        root: PathBuf::from(folder),
    }));
    tools.push(Box::new(ChangedSymbolsTool {
        root: PathBuf::from(folder),
    }));

    if write {
        tools.push(Box::new(PatchFileTool {
            root: PathBuf::from(folder),
        }));
        tools.push(Box::new(
            WriteFileTool::new().with_allowed_paths(allowed.clone()),
        ));
        tools.push(Box::new(EditFileTool::new().with_allowed_paths(allowed)));
    }

    tools
}

const MAX_WORKSPACE_FILE_BYTES: u64 = filesystem::MAX_FILE_BYTES;

/// A IA não decide o que está dentro da pasta autorizada: pede ao módulo Sistema
/// (`system::filesystem`) e apenas traduz o motivo da recusa para erro de ferramenta.
fn resolve_workspace_file(root: &Path, requested: &str) -> Result<PathBuf, ToolError> {
    filesystem::resolve_file(root, requested, MAX_WORKSPACE_FILE_BYTES).map_err(|error| {
        let message = error.to_string();
        match error {
            PathError::NotFound => ToolError::NotFound(message),
            PathError::RootUnavailable | PathError::Io(_) => ToolError::Failed(message),
            PathError::EmptyPath
            | PathError::OutsideRoot
            | PathError::NotRegularFile
            | PathError::NotDirectory
            | PathError::TooLarge { .. } => ToolError::InvalidArgs(message),
        }
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn apply_unique_patch(
    original: &str,
    expected: &str,
    replacement: &str,
) -> Result<String, ToolError> {
    if expected.is_empty() {
        return Err(ToolError::InvalidArgs(
            "O trecho esperado não pode ser vazio.".into(),
        ));
    }
    let count = original.matches(expected).count();
    if count != 1 {
        return Err(ToolError::Failed(format!(
            "Patch recusado: trecho encontrado {count} vezes; era necessária exatamente 1 ocorrência."
        )));
    }
    let updated = original.replacen(expected, replacement, 1);
    if updated.len() as u64 > MAX_WORKSPACE_FILE_BYTES {
        return Err(ToolError::InvalidArgs(
            "O resultado ultrapassa 200 KB.".into(),
        ));
    }
    Ok(updated)
}

fn line_excerpt(content: &str, start: usize, end: usize) -> Result<(String, usize), ToolError> {
    let total = content.lines().count();
    let start = start.max(1);
    let end = end.min(total.max(1));
    if end < start || end - start > 500 {
        return Err(ToolError::InvalidArgs(
            "Intervalo inválido: informe até 501 linhas.".into(),
        ));
    }
    let excerpt = content
        .lines()
        .skip(start - 1)
        .take(end - start + 1)
        .collect::<Vec<_>>()
        .join("\n");
    Ok((excerpt, total))
}

struct ReadRangeTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for ReadRangeTool {
    fn name(&self) -> &str {
        "read_range"
    }
    fn label(&self) -> &str {
        "Ler trecho de arquivo"
    }
    fn description(&self) -> &str {
        "Lê um intervalo de até 501 linhas de um arquivo textual dentro da pasta autorizada. Prefira esta ferramenta para inspecionar partes de arquivos grandes."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": {"type":"string","description":"Caminho absoluto ou relativo dentro da pasta autorizada."},
                "start": {"type":"integer","minimum":1,"description":"Primeira linha (começa em 1)."},
                "end": {"type":"integer","minimum":1,"description":"Última linha inclusiva; no máximo 501 linhas por chamada."}
            },
            "required":["path","start","end"]
        })
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let path = params["path"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Parâmetro 'path' obrigatório.".into()))?;
        let start = params["start"].as_u64().unwrap_or(1) as usize;
        let end = params["end"]
            .as_u64()
            .unwrap_or(start.saturating_add(79) as u64) as usize;
        let file = resolve_workspace_file(&self.root, path)?;
        let content = tokio::fs::read_to_string(&file).await.map_err(|e| {
            ToolError::Failed(format!(
                "Arquivo não é texto UTF-8 ou não pôde ser lido: {e}"
            ))
        })?;
        let (excerpt, total) = line_excerpt(&content, start, end)?;
        let output = json!({
            "path": file.to_string_lossy(),
            "start": start.max(1),
            "end": end.min(total.max(1)),
            "total_lines": total,
            "sha256": sha256_hex(content.as_bytes()),
            "content": excerpt
        });
        Ok(ToolResult {
            content: vec![Content::Text {
                text: output.to_string(),
            }],
            details: output,
        })
    }
}

struct PatchFileTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for PatchFileTool {
    fn name(&self) -> &str {
        "patch_file"
    }
    fn label(&self) -> &str {
        "Aplicar patch seguro"
    }
    fn description(&self) -> &str {
        "Altera um trecho literal único de um arquivo existente. Exige SHA-256 atual do arquivo (obtido lendo o conteúdo), cria backup, recusa trechos ausentes/duplicados e verifica novamente a versão antes de substituir. Só funciona dentro da pasta autorizada."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type":"object",
            "properties":{
                "path":{"type":"string","description":"Caminho do arquivo existente."},
                "expected_hash":{"type":"string","description":"SHA-256 do conteúdo atual completo do arquivo."},
                "expected":{"type":"string","description":"Trecho literal que deve aparecer exatamente uma vez."},
                "replacement":{"type":"string","description":"Novo trecho literal."}
            },
            "required":["path","expected_hash","expected","replacement"]
        })
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let path = params["path"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Parâmetro 'path' obrigatório.".into()))?;
        let expected_hash = params["expected_hash"].as_str().ok_or_else(|| {
            ToolError::InvalidArgs("Informe expected_hash (SHA-256 atual).".into())
        })?;
        let expected = params["expected"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Parâmetro 'expected' obrigatório.".into()))?;
        let replacement = params["replacement"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Parâmetro 'replacement' obrigatório.".into()))?;
        if expected.len() > 100_000 || replacement.len() > 100_000 {
            return Err(ToolError::InvalidArgs("Trechos limitados a 100 KB.".into()));
        }
        let file = resolve_workspace_file(&self.root, path)?;
        let metadata = tokio::fs::metadata(&file)
            .await
            .map_err(|e| ToolError::Failed(format!("Falha ao consultar arquivo: {e}")))?;
        let original = tokio::fs::read_to_string(&file)
            .await
            .map_err(|e| ToolError::Failed(format!("Arquivo não é texto UTF-8: {e}")))?;
        if sha256_hex(original.as_bytes()) != expected_hash {
            return Err(ToolError::Failed("Conflito: o arquivo mudou desde a leitura. Leia novamente antes de tentar o patch.".into()));
        }
        let updated = apply_unique_patch(&original, expected, replacement)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let backup = PathBuf::from(format!("{}.bak.{}", file.to_string_lossy(), stamp));
        tokio::fs::copy(&file, &backup)
            .await
            .map_err(|e| ToolError::Failed(format!("Falha ao criar backup: {e}")))?;
        let current = tokio::fs::read(&file)
            .await
            .map_err(|e| ToolError::Failed(format!("Falha ao revalidar arquivo: {e}")))?;
        if sha256_hex(&current) != expected_hash {
            return Err(ToolError::Failed(format!(
                "Conflito: o arquivo mudou durante a operação. O backup foi preservado em {}.",
                backup.display()
            )));
        }
        let temp = file.with_file_name(format!(
            ".grifo-{}-{}.tmp",
            file.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("workspace"),
            stamp
        ));
        tokio::fs::write(&temp, updated.as_bytes())
            .await
            .map_err(|e| ToolError::Failed(format!("Falha ao preparar arquivo temporário: {e}")))?;
        if let Err(e) = tokio::fs::set_permissions(&temp, metadata.permissions()).await {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(ToolError::Failed(format!(
                "Falha ao preservar permissões: {e}"
            )));
        }
        if let Err(e) = tokio::fs::rename(&temp, &file).await {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(ToolError::Failed(format!(
                "Falha ao substituir arquivo: {e}"
            )));
        }
        let result = json!({
            "success":true,
            "path":file.to_string_lossy(),
            "backup":backup.to_string_lossy(),
            "sha256_before":expected_hash,
            "sha256_after":sha256_hex(updated.as_bytes()),
            "replacements":1
        });
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}

struct GitSyncTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for GitSyncTool {
    fn name(&self) -> &str {
        "git_sync_history"
    }
    fn label(&self) -> &str {
        "Sincronizar memória Git"
    }
    fn description(&self) -> &str {
        "Importa até 100 commits recentes do repositório autorizado para o SQLite do Grifo, relacionando cada commit aos arquivos alterados. Atualiza somente a memória/indexação do Grifo; não modifica arquivos, branches ou commits Git."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type":"object",
            "properties":{"limit":{"type":"integer","minimum":1,"maximum":100}},
            "required":[]
        })
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let limit = params["limit"].as_u64().unwrap_or(30).clamp(1, 100) as usize;
        let result = git::sync_history_async(self.root.to_string_lossy().to_string(), limit)
            .await
            .map_err(ToolError::Failed)?;
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}

struct SymbolIndexTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for SymbolIndexTool {
    fn name(&self) -> &str {
        "symbol_index"
    }
    fn label(&self) -> &str {
        "Indexar símbolos e chamadas Rust"
    }
    fn description(&self) -> &str {
        "Varre arquivos .rs dentro da pasta autorizada e atualiza no SQLite o índice de funções, structs, enums, traits, módulos, tipos, constantes e referências de chamadas. Use antes de consultar impacto ou após mudanças no código. A análise é lexical e somente leitura; não compila nem executa o projeto."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{},"required":[]})
    }
    async fn execute(&self, _params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let result = crate::system::symbols::index_async(self.root.to_string_lossy().to_string())
            .await
            .map_err(ToolError::Failed)?;
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}
struct ChangedSymbolsTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for ChangedSymbolsTool {
    fn name(&self) -> &str {
        "git_changed_symbols"
    }
    fn label(&self) -> &str {
        "Identificar símbolos alterados no último commit"
    }
    fn description(&self) -> &str {
        "Cruza os hunks de linhas adicionadas/modificadas no diff HEAD^..HEAD com o índice de símbolos Rust atual e mostra quais funções/declarações sobrepõem as mudanças. Requer symbol_index atualizado no HEAD. Analisa somente o último commit e não inclui símbolos removidos."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string","description":"Caminho de arquivo .rs dentro da pasta autorizada."}},"required":["path"]})
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let path = params["path"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Informe path.".into()))?;
        let result = crate::system::symbols::changed_symbols_async(
            self.root.to_string_lossy().to_string(),
            path.to_string(),
        )
        .await
        .map_err(ToolError::Failed)?;
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}

struct SymbolImpactTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for SymbolImpactTool {
    fn name(&self) -> &str {
        "symbol_impact"
    }
    fn label(&self) -> &str {
        "Analisar impacto de símbolos"
    }
    fn description(&self) -> &str {
        "Consulta os símbolos e funções de um arquivo Rust indexado e encontra referências de chamadas em outros arquivos. Use symbol_index primeiro ou após alterações. Referências por nome podem ser ambíguas e devem ser confirmadas antes de editar."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{"path":{"type":"string","description":"Caminho absoluto ou relativo de um arquivo .rs dentro da pasta autorizada."}},"required":["path"]})
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let path = params["path"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Informe path.".into()))?;
        let result = crate::system::symbols::impact_async(
            self.root.to_string_lossy().to_string(),
            path.to_string(),
        )
        .await
        .map_err(ToolError::Failed)?;
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}

struct GitTreeImpactTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for GitTreeImpactTool {
    fn name(&self) -> &str {
        "git_tree_impact"
    }
    fn label(&self) -> &str {
        "Analisar impacto Git na Árvore"
    }
    fn description(&self) -> &str {
        "Cruza commits e arquivos alterados já sincronizados com os nós, funções e relações de entrada/saída cadastrados nas árvores SQLite. Use para descobrir quais partes conhecidas do projeto correspondem a arquivos modificados. É somente leitura; não inventa dependências e não modifica os bancos."
    }
    fn parameters_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "query":{"type":"string","description":"Filtro opcional por assunto de commit ou caminho; vazio analisa os commits recentes."},
            "limit":{"type":"integer","minimum":1,"maximum":30}
        },"required":[]})
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let query = params["query"].as_str().unwrap_or("").to_string();
        let limit = params["limit"].as_u64().unwrap_or(10).clamp(1, 30) as usize;
        let result = crate::octopus_hat::git_impact::impact_map_async(
            self.root.to_string_lossy().to_string(),
            query,
            limit,
        )
        .await
        .map_err(ToolError::Failed)?;
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}

struct GitHistorySearchTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for GitHistorySearchTool {
    fn name(&self) -> &str {
        "git_history_search"
    }
    fn label(&self) -> &str {
        "Pesquisar memória Git"
    }
    fn description(&self) -> &str {
        "Pesquisa no SQLite commits já sincronizados por assunto, autor ou caminho de arquivo. Use query vazia para listar commits recentes. Se a memória estiver vazia ou desatualizada, execute git_sync_history primeiro."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type":"object",
            "properties":{
                "query":{"type":"string","description":"Termo para pesquisar em assunto, autor ou caminho; vazio lista recentes."},
                "limit":{"type":"integer","minimum":1,"maximum":100}
            },
            "required":["query"]
        })
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let query = params["query"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Informe query.".into()))?;
        let limit = params["limit"].as_u64().unwrap_or(20).clamp(1, 100) as usize;
        let result = git::search_history_async(
            self.root.to_string_lossy().to_string(),
            query.to_string(),
            limit,
        )
        .await
        .map_err(ToolError::Failed)?;
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}

struct GitInspectTool {
    root: PathBuf,
}

#[async_trait]
impl AgentTool for GitInspectTool {
    fn name(&self) -> &str {
        "git_inspect"
    }
    fn label(&self) -> &str {
        "Inspecionar Git"
    }
    fn description(&self) -> &str {
        "Consulta somente leitura o repositório Git da pasta autorizada. Operações: status, diff (resumo), diff_full (patch), diff_staged (patch staged), log (histórico) e branches. Não altera arquivos nem executa comandos arbitrários."
    }
    fn parameters_schema(&self) -> Value {
        json!({
            "type":"object",
            "properties":{
                "operation":{"type":"string","enum":["status","diff","diff_full","diff_staged","log","branches"]},
                "limit":{"type":"integer","minimum":1,"maximum":30,"description":"Quantidade de commits para log (padrão 10)."}
            },
            "required":["operation"]
        })
    }
    async fn execute(&self, params: Value, _ctx: ToolContext) -> Result<ToolResult, ToolError> {
        let operation = params["operation"]
            .as_str()
            .ok_or_else(|| ToolError::InvalidArgs("Informe operation.".into()))?;
        let limit = params["limit"].as_u64().unwrap_or(10).clamp(1, 30) as usize;
        let result = git::inspect_async(
            self.root.to_string_lossy().to_string(),
            operation.to_string(),
            limit,
        )
        .await
        .map_err(ToolError::Failed)?;
        Ok(ToolResult {
            content: vec![Content::Text {
                text: result.to_string(),
            }],
            details: result,
        })
    }
}

/// Nomes dos parâmetros de uma ferramenta, tirados do JSON Schema.
fn describe_params(schema: &Value) -> String {
    schema
        .get("properties")
        .and_then(|p| p.as_object())
        .map(|props| props.keys().cloned().collect::<Vec<_>>().join(", "))
        .unwrap_or_default()
}

fn system_prompt(folder: &str, tools: &[Box<dyn AgentTool>], free_mode: bool) -> String {
    let folder = if folder.trim().is_empty() {
        "nenhuma ainda (o usuário não autorizou uma pasta)"
    } else {
        folder
    };
    let mut prompt = if free_mode {
        format!(
            "Você é uma IA externa trabalhando por meio do Grifo Agente. \
             O Grifo fornece ferramentas e controla o acesso ao computador; você é livre para \
             raciocinar, explorar, propor estratégias e decidir a sequência de trabalho que \
             considerar melhor para atender ao usuário. Não siga um roteiro de análise imposto \
             pelo Grifo quando outro caminho for mais adequado. Não faça revisões gerais nem \
             refatorações fora do pedido só por iniciativa própria. A pasta autorizada é: {folder}. \
             Responda em português do Brasil, salvo pedido diferente."
        )
    } else {
        format!(
            "Você é o Grifo Agente, um assistente prestativo. Responda sempre em português do Brasil, \
             de forma clara e direta. A pasta de trabalho autorizada é: {folder}"
        )
    };

    if !tools.is_empty() {
        prompt.push_str(
            "\n\nVocê pode usar as ferramentas do Grifo. Para usar uma, responda SOMENTE com um objeto JSON \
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
        if free_mode {
            prompt.push_str(&format!(
                "\nEscolha livremente quais ferramentas usar e em que ordem. Você pode fazer \
                 perguntas, investigar, implementar e validar dentro do pedido do usuário. \
                 Não precisa pedir autorização para cada leitura ou edição já permitida pelas \
                 configurações do Grifo. Ainda assim, nunca ultrapasse a pasta autorizada, nunca \
                 tente obter segredos, não invente resultados e não declare uma alteração concluída \
                 sem confirmação da ferramenta. O Grifo não oferece shell arbitrário. Use caminhos \
                 absolutos dentro de {folder}.\n"
            ));
        } else {
            prompt.push_str(&format!(
                "Use SEMPRE caminhos absolutos que comecem com {folder}. Você só enxerga essa pasta. \
                 Para consultar versionamento, use git_inspect (status, diff, diff_full, diff_staged, log, branches). Para indexar o histórico e ligar commits a arquivos no SQLite, use git_sync_history; para recuperar alterações antigas por assunto, autor ou arquivo, use git_history_search; para cruzar arquivos alterados com nós, funções e relações da Árvore, use git_tree_impact; para indexar declarações e chamadas Rust, use symbol_index; para localizar arquivos e funções que chamam símbolos de um arquivo, use symbol_impact; para identificar funções e declarações atingidas pelas linhas modificadas no último commit, use git_changed_symbols. Primeiro execute symbol_index no estado atual do HEAD. Reindexe depois de mudanças. Sincronize o histórico Git antes da análise se ele estiver vazio ou desatualizado. Essas operações não alteram o repositório. A pasta autorizada precisa ser exatamente a raiz Git. Nunca tente comandos Git por outros meios. \
                 Para obter o hash correto, use read_range: ele retorna o SHA-256 do arquivo inteiro mesmo quando entrega só um trecho. Para alterações, prefira patch_file e copie esse hash; nunca calcule ou invente o hash. Se houver conflito, leia novamente. \
                 Nunca invente hashes nem declare uma alteração concluída sem o resultado da ferramenta. \
                 Depois de receber o resultado de uma ferramenta, responda ao usuário normalmente, \
                 em português e sem JSON."
            ));
        }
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

fn snapshot_tool_paths(root: &Path, args: &Value) -> Vec<Value> {
    let root = match root.canonicalize() {
        Ok(p) => p,
        Err(_) => return Vec::new(),
    };
    let mut requested = Vec::new();
    for key in ["path", "file_path", "file"] {
        if let Some(path) = args.get(key).and_then(Value::as_str) {
            requested.push(path.to_string());
        }
    }
    if let Some(paths) = args.get("paths").and_then(Value::as_array) {
        for path in paths.iter().filter_map(Value::as_str) {
            requested.push(path.to_string());
        }
    }
    let mut snapshots = Vec::new();
    for raw in requested {
        let input = Path::new(raw.trim());
        if raw.trim().is_empty() {
            continue;
        }
        let candidate = if input.is_absolute() {
            input.to_path_buf()
        } else {
            root.join(input)
        };
        let (path, exists) = if let Ok(canonical) = candidate.canonicalize() {
            if !canonical.starts_with(&root) {
                continue;
            }
            (canonical, true)
        } else {
            let Some(parent) = candidate.parent() else {
                continue;
            };
            let Ok(parent) = parent.canonicalize() else {
                continue;
            };
            if !parent.starts_with(&root) {
                continue;
            }
            let Some(name) = candidate.file_name() else {
                continue;
            };
            (parent.join(name), false)
        };
        let Ok(relative) = path.strip_prefix(&root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        let mut hash = Value::Null;
        let mut size = Value::Null;
        if exists {
            if let Ok(metadata) = std::fs::metadata(&path) {
                if metadata.is_file() && metadata.len() <= 2_000_000 {
                    if let Ok(bytes) = std::fs::read(&path) {
                        let digest = Sha256::digest(&bytes)
                            .iter()
                            .map(|b| format!("{b:02x}"))
                            .collect::<String>();
                        hash = json!(digest);
                        size = json!(metadata.len() as i64);
                    }
                }
            }
        }
        snapshots.push(json!({"path":relative,"exists":exists,"sha256":hash,"size_bytes":size}));
    }
    snapshots
}

fn changed_artifacts(before: &[Value], after: &[Value]) -> Vec<Value> {
    let mut changed = Vec::new();
    for current in after {
        let path = current["path"].as_str().unwrap_or("");
        let previous = before.iter().find(|v| v["path"].as_str() == Some(path));
        let before_exists = previous
            .map(|v| v["exists"].as_bool().unwrap_or(false))
            .unwrap_or(false);
        let after_exists = current["exists"].as_bool().unwrap_or(false);
        let before_hash = previous.and_then(|v| v["sha256"].as_str());
        let after_hash = current["sha256"].as_str();
        if before_exists == after_exists && before_hash == after_hash {
            continue;
        }
        let state = if !before_exists && after_exists {
            "created"
        } else if before_exists && !after_exists {
            "deleted"
        } else {
            "modified"
        };
        changed.push(json!({
         "path":path,"before_sha256":before_hash,"after_sha256":after_hash,
         "size_bytes":current["size_bytes"].as_i64(),"state":state
        }));
    }
    changed
}

/// Executa uma ferramenta do Yoagent. Devolve (texto, deu_erro).
async fn run_tool(
    tools: &[Box<dyn AgentTool>],
    name: &str,
    args: Value,
    mission_id: Option<i64>,
    max_chars: usize,
    workspace: &str,
) -> (String, bool) {
    let Some(tool) = tools.iter().find(|t| t.name() == name) else {
        return ("Ferramenta desconhecida.".into(), true);
    };
    let observed = args.clone();
    let root = PathBuf::from(workspace);
    let before = snapshot_tool_paths(&root, &observed);
    let (output, failed) = match tool.execute(args, ToolContext::new("call", name)).await {
        Ok(result) => {
            let text = result
                .content
                .iter()
                .filter_map(|p| match p {
                    Content::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
            let clipped: String = text.chars().take(max_chars).collect();
            if clipped.len() < text.len() {
                (format!("{}\n[resultado cortado]", clipped), false)
            } else {
                (clipped, false)
            }
        }
        Err(e) => (format!("Erro: {}", e), true),
    };
    if let Some(id) = mission_id {
        let after = snapshot_tool_paths(&root, &observed);
        let artifacts = changed_artifacts(&before, &after);
        let n = name.to_string();
        let recorded = output.clone();
        let _ = tokio::task::spawn_blocking(move || {
            crate::sentinel::record_tool_event(id, &n, observed, &recorded, failed, artifacts)
        })
        .await;
    }
    (output, failed)
}
/// Resumo curto do argumento principal de uma ferramenta, para mostrar na tela.
fn tool_detail(args: &Value) -> String {
    for key in ["path", "pattern", "command", "start"] {
        if let Some(text) = args.get(key).and_then(|v| v.as_str()) {
            return text.chars().take(120).collect();
        }
    }
    String::new()
}

fn extract_work_task_id(packet: &str) -> Option<i64> {
    let first_line = packet.lines().next()?.trim();
    let id = first_line
        .strip_prefix("# Tarefa Grifo #")?
        .trim()
        .parse::<i64>()
        .ok()?;
    (id > 0).then_some(id)
}
async fn mark_mission_interrupted(mission_id: Option<i64>) {
    if let Some(id) = mission_id {
        let _ =
            tokio::task::spawn_blocking(move || crate::sentinel::finish_mission(id, "interrupted"))
                .await;
    }
}
pub async fn chat(
    State(state): State<SharedConfig>,
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(input): Json<ChatRequest>,
) -> Response {
    // A seleção do Orquestrador tem precedência, mas o chat não depende dela.
    // Se não houver conexão selecionada/disponível no catálogo, usa a Single IA.
    // Se ambos estiverem vazios, informa como configurar um executor.
    let selected_config = if let Some(provider_id) = input.provider_id {
        match crate::intelligence::providers::runtime::select_provider(provider_id).await {
            Ok(value) => Some(value),
            Err(error) => return json_error(StatusCode::BAD_GATEWAY, &error),
        }
    } else {
        match crate::intelligence::providers::runtime::select().await {
            Ok(value) => value,
            Err(error) => return json_error(StatusCode::BAD_GATEWAY, &error),
        }
    };
    let single_config = state.read().await.clone();
    let config = match choose_chat_config(single_config, selected_config) {
        Ok(config) => config,
        Err(error) => return json_error(StatusCode::BAD_REQUEST, &error),
    };

    // Separa a última mensagem (o prompt) do histórico anterior
    // Modos de ferramenta (livre, DIF, LEGO) usam o contexto ampliado; DIF e LEGO ainda
    // acrescentam as próprias ferramentas e instruções (módulo `modes`).
    let chat_mode = crate::modes::ChatMode::parse(&input.mode);
    let free_mode = chat_mode.is_tool_driven();
    let mut messages = input.messages;
    let mut last = match messages.pop() {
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
    model.context_window = if free_mode { 32768 } else { CONTEXT_TOKENS };
    model.max_tokens = if free_mode { 8192 } else { MAX_OUTPUT_TOKENS };

    let use_tools = input.tools || input.write;
    let write = input.write;
    // A pasta autorizada vem do módulo Sistema; a configuração da IA não a conhece.
    let folder = current_folder(&system_state).await.unwrap_or_default();
    if use_tools && folder.trim().is_empty() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Configure a pasta autorizada antes de usar as ferramentas do Grifo.",
        );
    }
    let api_key = config.api_key_or_dummy();

    let mission_task_id = extract_work_task_id(&last.content);
    let sentinel_enabled = tokio::task::spawn_blocking(crate::sentinel::is_enabled)
        .await
        .unwrap_or(false);
    if use_tools && sentinel_enabled {
        if let Some(task_id) = mission_task_id {
            let workspace = folder.clone();
            if let Ok(Ok(report)) = tokio::task::spawn_blocking(move || {
                crate::sentinel::revalidate_task_artifacts(task_id, &workspace)
            })
            .await
            {
                let changed = report["changed_or_missing"].as_u64().unwrap_or(0);
                last.content.push_str(&format!(
                    "\n\n## Pré-verificação de continuidade\nO Grifo conferiu {} artefato(s) registrados. {} estão diferentes, ausentes ou indisponíveis. Confira os caminhos e hashes antes de editar; não sobrescreva mudanças posteriores sem entender a divergência.\n{}",
                    report["checked"], changed, report["artifacts"]
                ));
            }
        }
    }
    let mission_goal = last.content.clone();
    let executor_provider = config.provider.clone();
    let executor_model = config.model_id();
    let mission_id = if use_tools && sentinel_enabled {
        match tokio::task::spawn_blocking(move || {
            crate::sentinel::start_mission(
                &mission_goal,
                mission_task_id,
                &executor_provider,
                &executor_model,
            )
        })
        .await
        {
            Ok(Ok(id)) => Some(id),
            Ok(Err(e)) => {
                eprintln!("Sentinela: {}", e);
                None
            }
            Err(e) => {
                eprintln!("Sentinela: {}", e);
                None
            }
        }
    } else {
        None
    };
    let (tx, rx) = mpsc::unbounded_channel::<String>();

    tokio::spawn(async move {
        let send = |value: Value| tx.send(value.to_string()).is_ok();

        // As ferramentas ficam comigo (não são dadas ao Agent): o modelo as
        // pede por texto e eu as executo, presas na pasta autorizada.
        let mut tools = if use_tools {
            build_tools(&folder, write)
        } else {
            Vec::new()
        };
        if use_tools {
            tools.extend(crate::modes::tools::extra_tools(chat_mode, &folder, write));
        }
        let known: Vec<String> = tools.iter().map(|t| t.name().to_string()).collect();
        let max_tool_rounds = if free_mode { 24 } else { MAX_TOOL_ROUNDS };
        let max_tool_chars = if free_mode { 20000 } else { MAX_TOOL_CHARS };

        let mut agent = Agent::from_config(model)
            // Llamafile/Ollama ignoram a chave, mas o Yoagent não gosta de chave vazia
            .with_api_key(api_key)
            .with_system_prompt(format!(
                "{}{}",
                system_prompt(&folder, &tools, free_mode),
                chat_mode.prompt_addendum()
            ))
            .with_messages(history);

        let mut next_prompt = last.content;
        let mut got_text = false;
        let mut last_error: Option<String> = None;
        let mut mission_had_tool_error = false;
        let mut mission_interrupted = false;

        for round in 0..=max_tool_rounds {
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
                                mark_mission_interrupted(mission_id).await;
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
                            mark_mission_interrupted(mission_id).await;
                            agent.abort();
                            return;
                        }
                    }
                    AgentEvent::AgentEnd { .. } => break,
                    _ => {}
                }
            }

            if stalled {
                mission_interrupted = true;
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
                if round < max_tool_rounds {
                    let detail = tool_detail(&args);
                    if !send(json!({ "type": "tool", "name": name, "detail": detail })) {
                        mark_mission_interrupted(mission_id).await;
                        agent.abort();
                        return;
                    }

                    let (output, failed) =
                        run_tool(&tools, &name, args, mission_id, max_tool_chars, &folder).await;
                    mission_had_tool_error |= failed;

                    if !send(json!({ "type": "tool_end", "name": name, "error": failed })) {
                        mark_mission_interrupted(mission_id).await;
                        agent.abort();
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

        let mission_failed = last_error.is_some();
        if !got_text {
            let message = last_error.unwrap_or_else(|| "O modelo não devolveu texto.".into());
            let _ = send(json!({ "type": "error", "message": message }));
        }
        if let Some(id) = mission_id {
            let status = if mission_interrupted {
                "interrupted"
            } else if mission_failed {
                "failed"
            } else if mission_had_tool_error {
                "partial"
            } else {
                "completed"
            };
            let _ =
                tokio::task::spawn_blocking(move || crate::sentinel::finish_mission(id, status))
                    .await;
        }
        let _ = send(json!({ "type": "done" }));
    });

    let stream = UnboundedReceiverStream::new(rx)
        .map(|data| Ok::<Event, Infallible>(Event::default().data(data)));

    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}

#[cfg(test)]
mod workspace_tool_tests {
    use super::{
        apply_unique_patch, changed_artifacts, choose_chat_config, default_chat_mode,
        extract_work_task_id, line_excerpt, sha256_hex, snapshot_tool_paths, system_prompt,
        AgentConfig,
    };
    use serde_json::json;

    fn test_config(provider: &str, model: &str) -> AgentConfig {
        AgentConfig {
            provider: provider.into(),
            base_url: "http://127.0.0.1:8080/v1".into(),
            api_key: String::new(),
            model: model.into(),
        }
    }

    #[test]
    fn chat_request_keeps_global_routing_when_provider_is_omitted() {
        let request: super::ChatRequest = serde_json::from_value(json!({
            "messages": [{"role":"user","content":"oi"}]
        }))
        .unwrap();
        assert_eq!(request.provider_id, None);
    }

    #[test]
    fn chat_request_accepts_an_explicit_cell_provider() {
        let request: super::ChatRequest = serde_json::from_value(json!({
            "messages": [{"role":"user","content":"oi"}],
            "provider_id": 42
        }))
        .unwrap();
        assert_eq!(request.provider_id, Some(42));
    }

    #[test]
    fn chat_uses_orchestrator_without_single_config() {
        let selected = choose_chat_config(None, Some(test_config("llamafile", "orchestrated")));
        assert_eq!(selected.unwrap().model, "orchestrated");
    }

    #[test]
    fn chat_falls_back_to_single_when_orchestrator_has_no_executor() {
        let selected = choose_chat_config(Some(test_config("llamafile", "single")), None);
        assert_eq!(selected.unwrap().model, "single");
    }

    #[test]
    fn chat_requires_single_or_orchestrator_executor() {
        let selected = choose_chat_config(None, None);
        assert!(selected.unwrap_err().contains("Nenhuma IA está disponível"));
    }

    #[test]
    fn extracts_task_id_only_from_task_packet_header() {
        assert_eq!(
            extract_work_task_id("# Tarefa Grifo #42\n\nObjetivo"),
            Some(42)
        );
        assert_eq!(extract_work_task_id("Tarefa #42"), None);
        assert_eq!(extract_work_task_id("# Tarefa Grifo #0\n"), None);
    }
    #[test]
    fn sentinel_snapshots_record_only_real_file_changes_inside_workspace() {
        let unique = format!(
            "grifo-sentinel-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("sample.txt");
        std::fs::write(&file, "before").unwrap();
        let args = json!({"path":"sample.txt"});
        let before = snapshot_tool_paths(&root, &args);
        std::fs::write(&file, "after").unwrap();
        let after = snapshot_tool_paths(&root, &args);
        let changes = changed_artifacts(&before, &after);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0]["path"], "sample.txt");
        assert_eq!(changes[0]["state"], "modified");
        assert_ne!(changes[0]["before_sha256"], changes[0]["after_sha256"]);
        assert!(snapshot_tool_paths(&root, &json!({"path":"../outside.txt"})).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn old_chat_clients_default_to_guided_mode() {
        assert_eq!(default_chat_mode(), "guided");
    }

    #[test]
    fn free_mode_does_not_inject_the_guided_workflow() {
        let free = system_prompt("/workspace", &[], true);
        let guided = system_prompt("/workspace", &[], false);
        assert!(free.contains("livre para"));
        assert!(!free.contains("Primeiro execute symbol_index"));
        assert!(guided.contains("Você é o Grifo Agente"));
    }

    #[test]
    fn patch_replaces_exactly_one_occurrence() {
        let result = apply_unique_patch("alpha\nbeta\n", "beta", "gamma").unwrap();
        assert_eq!(result, "alpha\ngamma\n");
    }

    #[test]
    fn patch_refuses_missing_or_ambiguous_text() {
        assert!(apply_unique_patch("alpha\n", "beta", "x").is_err());
        assert!(apply_unique_patch("same same", "same", "x").is_err());
    }

    #[test]
    fn line_excerpt_returns_requested_inclusive_range() {
        let (excerpt, total) = line_excerpt("one\ntwo\nthree\nfour", 2, 3).unwrap();
        assert_eq!(excerpt, "two\nthree");
        assert_eq!(total, 4);
    }

    #[test]
    fn sha256_is_stable_for_same_content() {
        assert_eq!(sha256_hex(b"grifo"), sha256_hex(b"grifo"));
        assert_ne!(sha256_hex(b"grifo"), sha256_hex(b"grifo!"));
    }
}
