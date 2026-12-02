
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};

use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::services::ServeDir;

use crate::config::AgentConfig;

pub type SharedConfig = Arc<RwLock<Option<AgentConfig>>>;


pub fn create_router(config: SharedConfig) -> Router {
    // Prefere ./web (a pasta do projeto onde o servidor roda); se não existir,
    // usa o caminho fixado na compilação.
    let web_directory = if std::path::Path::new("web").is_dir() {
        "web".to_string()
    } else {
        concat!(env!("CARGO_MANIFEST_DIR"), "/web").to_string()
    };

    Router::new()
    .route("/api/config", post(save_config).get(get_config))
    .route("/api/test", post(test_connection))
    .route("/api/chat", post(crate::runner::chat))
    .route("/api/history", get(get_history).post(save_history))
    .route("/api/fs/list", get(fs_list))
    .route("/api/fs/read", get(fs_read))
    .fallback_service(
        ServeDir::new(web_directory)
        .append_index_html_on_directories(true)
    )
    .with_state(config)
}


async fn save_config(
    State(state): State<SharedConfig>,
                     Json(input): Json<AgentConfig>,
) -> impl IntoResponse {
    let config = match input.validate() {
        Ok(config) => config,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "success": false,
                    "message": error
                })),
            );
        }
    };

    // Salvar configuração no arquivo local
    let serialized = match serde_json::to_string_pretty(&config) {
        Ok(data) => data,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "success": false,
                    "message": "Erro ao serializar configuração."
                })),
            );
        }
    };

    if let Err(error) = tokio::fs::write("grifo-config.json", serialized).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "success": false,
                "message": format!("Erro ao salvar: {}", error)
            })),
        );
    }

    *state.write().await = Some(config.clone());

    (
        StatusCode::OK,
     Json(json!({
         "success": true,
         "message": "Configurações salvas.",
         "config": config
     })),
    )
}

async fn get_config(
    State(state): State<SharedConfig>,
) -> impl IntoResponse {
    match state.read().await.as_ref() {
        Some(config) => Json(json!({
            "success": true,
            "config": config
        })),
        None => Json(json!({
            "success": false,
            "message": "Nenhuma configuração carregada."
        })),
    }
}

async fn test_connection(
    State(state): State<SharedConfig>,
) -> impl IntoResponse {
    let config = match state.read().await.clone() {
        Some(config) => config,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "success": false,
                    "message": "Salve as configurações antes de testar."
                })),
            );
        }
    };

    let url = format!(
        "{}/models",
        config.llamafile_url.trim_end_matches('/')
    );

    let response = match reqwest::Client::new()
    .get(&url)
    .timeout(std::time::Duration::from_secs(10))
    .send()
    .await
    {
        Ok(response) => response,
        Err(error) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "success": false,
                    "message": format!("Não foi possível conectar: {}", error)
                })),
            );
        }
    };

    if !response.status().is_success() {
        return (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "success": false,
                "message": format!("Servidor respondeu com HTTP {}", response.status())
            })),
        );
    }

    let data: Value = match response.json().await {
        Ok(data) => data,
        Err(_) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "success": false,
                    "message": "Resposta inválida da API de modelos."
                })),
            );
        }
    };

    let models = data["data"]
    .as_array()
    .map(|items| {
        items.iter()
        .filter_map(|item| item["id"].as_str())
        .collect::<Vec<_>>()
    })
    .unwrap_or_default();

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "message": "Conexão com Llamafile estabelecida!",
            "models": models
        })),
    )
}


fn error_response(status: StatusCode, message: impl Into<String>) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({ "success": false, "message": message.into() })),
    )
}

// ==========================================================
// Arquivos: só dentro da pasta autorizada
// ==========================================================

#[derive(Debug, Deserialize)]
struct PathQuery {
    path: Option<String>,
}

const MAX_READ_BYTES: u64 = 200_000;

/// Junta o caminho pedido à pasta autorizada e garante que o resultado
/// continua dentro dela (bloqueia "../" e links simbólicos para fora).
fn resolve_inside(root: &str, requested: &str) -> Result<PathBuf, String> {
    let root = PathBuf::from(root)
        .canonicalize()
        .map_err(|_| "A pasta autorizada não existe mais.".to_string())?;

    let requested = requested.trim();
    // Aceita caminho absoluto desde que comece na pasta autorizada
    // (é o que /listar mostra e o que o modelo costuma usar)
    let joined = if std::path::Path::new(requested).starts_with(&root) {
        PathBuf::from(requested)
    } else {
        root.join(requested.trim_start_matches('/'))
    };
    let full = joined
        .canonicalize()
        .map_err(|_| "Caminho não encontrado.".to_string())?;

    if !full.starts_with(&root) {
        return Err("Esse caminho está fora da pasta autorizada.".into());
    }

    Ok(full)
}

async fn fs_list(
    State(state): State<SharedConfig>,
    Query(query): Query<PathQuery>,
) -> impl IntoResponse {
    let config = match state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro.")
        }
    };

    let dir = match resolve_inside(&config.agent_folder, query.path.as_deref().unwrap_or("")) {
        Ok(path) => path,
        Err(error) => return error_response(StatusCode::BAD_REQUEST, error),
    };

    let mut reader = match tokio::fs::read_dir(&dir).await {
        Ok(reader) => reader,
        Err(_) => return error_response(StatusCode::BAD_REQUEST, "Não foi possível abrir a pasta."),
    };

    let mut entries: Vec<(String, bool)> = Vec::new();
    while let Ok(Some(entry)) = reader.next_entry().await {
        let is_dir = entry.file_type().await.map(|t| t.is_dir()).unwrap_or(false);
        entries.push((entry.file_name().to_string_lossy().to_string(), is_dir));
    }

    // Pastas primeiro, depois ordem alfabética
    entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));

    let entries: Vec<Value> = entries
        .into_iter()
        .take(300)
        .map(|(name, dir)| json!({ "name": name, "dir": dir }))
        .collect();

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "path": dir.to_string_lossy(),
            "entries": entries
        })),
    )
}

async fn fs_read(
    State(state): State<SharedConfig>,
    Query(query): Query<PathQuery>,
) -> impl IntoResponse {
    let config = match state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro.")
        }
    };

    let requested = query.path.unwrap_or_default();
    if requested.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "Informe o nome do arquivo.");
    }

    let file = match resolve_inside(&config.agent_folder, &requested) {
        Ok(path) => path,
        Err(error) => return error_response(StatusCode::BAD_REQUEST, error),
    };

    let metadata = match tokio::fs::metadata(&file).await {
        Ok(metadata) => metadata,
        Err(_) => return error_response(StatusCode::BAD_REQUEST, "Não foi possível ler o arquivo."),
    };

    if !metadata.is_file() {
        return error_response(StatusCode::BAD_REQUEST, "Isso não é um arquivo. Use /listar.");
    }

    if metadata.len() > MAX_READ_BYTES {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Arquivo grande demais (limite de 200 KB).",
        );
    }

    match tokio::fs::read_to_string(&file).await {
        Ok(content) => (
            StatusCode::OK,
            Json(json!({
                "success": true,
                "path": file.to_string_lossy(),
                "content": content
            })),
        ),
        Err(_) => error_response(
            StatusCode::BAD_REQUEST,
            "O arquivo não é texto (ou não está em UTF-8).",
        ),
    }
}


#[derive(Debug, Deserialize)]
struct HistoryPayload {
    messages: Vec<crate::runner::ChatMessage>,
}

async fn get_history() -> axum::response::Response {
    let loaded = tokio::task::spawn_blocking(crate::database::load_history).await;
    let loaded = match loaded {
        Ok(result) => result,
        Err(error) => return error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    };
    match loaded {
        Ok(messages) => (StatusCode::OK, Json(json!({"success": true, "messages": messages}))).into_response(),
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    }
}

async fn save_history(Json(input): Json<HistoryPayload>) -> impl IntoResponse {
    let messages: Vec<(String, String)> = input.messages.into_iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .map(|m| (m.role, m.content))
        .collect();
    let saved = tokio::task::spawn_blocking(move || crate::database::replace_history(&messages)).await;
    let saved = match saved {
        Ok(result) => result,
        Err(error) => return error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    };
    match saved {
        Ok(()) => (StatusCode::OK, Json(json!({"success": true}))).into_response(),
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    }
}
