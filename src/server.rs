use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    middleware,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};

use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::services::ServeDir;

use crate::intelligence::config::{AgentConfig, SharedConfig};
use crate::system::config::{current_folder, SharedSystemConfig, SystemConfig};
use crate::system::filesystem;
use crate::system::tree;

#[derive(Debug, Deserialize)]
struct SubmitTaskInput {
    kind: String,
    #[serde(default)]
    payload: Value,
}

async fn submit_background_task(
    Extension(scheduler): Extension<Arc<crate::core::scheduler::TaskScheduler>>,
    Json(input): Json<SubmitTaskInput>,
) -> Response {
    match scheduler.submit(input.kind.trim(), input.payload).await {
        Ok(task) => (
            StatusCode::ACCEPTED,
            Json(json!({"success":true,"task":task})),
        )
            .into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn get_background_task(
    Extension(scheduler): Extension<Arc<crate::core::scheduler::TaskScheduler>>,
    Path(id): Path<u64>,
) -> Response {
    match scheduler.get(id).await {
        Some(task) => (StatusCode::OK, Json(json!({"success":true,"task":task}))).into_response(),
        None => error_response(StatusCode::NOT_FOUND, "Tarefa não encontrada.").into_response(),
    }
}

async fn list_background_tasks(
    Extension(scheduler): Extension<Arc<crate::core::scheduler::TaskScheduler>>,
) -> Response {
    (
        StatusCode::OK,
        Json(json!({"success":true,"tasks":scheduler.list().await})),
    )
        .into_response()
}

async fn create_work_task(Json(input): Json<crate::ant_hat::CreateWorkTask>) -> Response {
    match crate::ant_hat::create(input) {
        Ok(task) => match crate::ant_hat::packet(task.id) {
            Ok(packet) => (StatusCode::CREATED, Json(packet)).into_response(),
            Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error).into_response(),
        },
        Err(error) => error_response(StatusCode::BAD_REQUEST, &error).into_response(),
    }
}

async fn list_work_tasks() -> Response {
    match tokio::task::spawn_blocking(crate::ant_hat::list).await {
        Ok(Ok(tasks)) => {
            (StatusCode::OK, Json(json!({"success":true,"tasks":tasks}))).into_response()
        }
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível listar as tarefas.",
        )
        .into_response(),
    }
}

async fn get_work_task(Path(id): Path<i64>) -> Response {
    match tokio::task::spawn_blocking(move || crate::ant_hat::get(id)).await {
        Ok(Ok(Some(task))) => {
            (StatusCode::OK, Json(json!({"success":true,"task":task}))).into_response()
        }
        Ok(Ok(None)) => {
            error_response(StatusCode::NOT_FOUND, "Tarefa não encontrada.").into_response()
        }
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível consultar a tarefa.",
        )
        .into_response(),
    }
}

async fn update_work_task_status(
    Path(id): Path<i64>,
    Json(input): Json<crate::ant_hat::UpdateWorkTaskStatus>,
) -> Response {
    let status = input.status;
    let note = input.note;
    match tokio::task::spawn_blocking(move || crate::ant_hat::set_status(id, &status, &note)).await
    {
        Ok(Ok(task)) => (StatusCode::OK, Json(json!({"success":true,"task":task}))).into_response(),
        Ok(Err(error)) if error == "Tarefa não encontrada." => {
            error_response(StatusCode::NOT_FOUND, &error).into_response()
        }
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, &error).into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

#[derive(Debug, Deserialize)]
struct ArchiveConversationBody {
    session_id: String,
    #[serde(default)]
    messages: Vec<crate::history_memory::ConversationMessage>,
}

async fn archive_project_conversation(
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(body): Json<ArchiveConversationBody>,
) -> Response {
    let workspace = match current_folder(&system_state).await {
        Some(folder) => folder,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta do projeto antes de arquivar conversas.",
            )
            .into_response()
        }
    };
    let archive = crate::history_memory::ConversationArchive {
        session_id: body.session_id,
        messages: body.messages,
    };
    match tokio::task::spawn_blocking(move || {
        crate::history_memory::archive_conversation(&workspace, archive)
    })
    .await
    {
        Ok(Ok(result)) => (StatusCode::OK, Json(result)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

async fn get_work_task_context(
    Extension(system_state): Extension<SharedSystemConfig>,
    Path(id): Path<i64>,
) -> Response {
    let workspace = current_folder(&system_state).await;
    match tokio::task::spawn_blocking(move || {
        crate::ant_hat::context_packet_with_workspace(id, workspace.as_deref())
    })
    .await
    {
        Ok(Ok(context)) => (StatusCode::OK, Json(context)).into_response(),
        Ok(Err(error)) if error == "Tarefa não encontrada." => {
            error_response(StatusCode::NOT_FOUND, &error).into_response()
        }
        Ok(Err(error)) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error).into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

async fn create_work_task_handoff(
    Extension(system_state): Extension<SharedSystemConfig>,
    Path(id): Path<i64>,
) -> Response {
    let workspace = current_folder(&system_state).await;
    match tokio::task::spawn_blocking(move || {
        crate::ant_hat::create_handoff_with_workspace(id, workspace.as_deref())
    })
    .await
    {
        Ok(Ok(handoff)) => (StatusCode::CREATED, Json(handoff)).into_response(),
        Ok(Err(error)) if error == "Tarefa não encontrada." => {
            error_response(StatusCode::NOT_FOUND, &error).into_response()
        }
        Ok(Err(error)) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error).into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

async fn get_work_task_handoff_version(Path((id, version)): Path<(i64, i64)>) -> Response {
    match tokio::task::spawn_blocking(move || crate::handoff::get_version(id, version)).await {
        Ok(Ok(Some(snapshot))) => (
            StatusCode::OK,
            Json(json!({
                "success": true,
                "task_id": id,
                "version": version,
                "snapshot": snapshot
            })),
        )
            .into_response(),
        Ok(Ok(None)) => error_response(StatusCode::NOT_FOUND, "Versão de Handoff não encontrada.")
            .into_response(),
        Ok(Err(error)) => error_response(StatusCode::UNPROCESSABLE_ENTITY, &error).into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

async fn render_work_task_handoff(
    Path((id, version, format)): Path<(i64, i64, String)>,
) -> Response {
    match tokio::task::spawn_blocking(move || crate::handoff::render_version(id, version, &format))
        .await
    {
        Ok(Ok(Some(rendered))) => (StatusCode::OK, Json(rendered)).into_response(),
        Ok(Ok(None)) => error_response(StatusCode::NOT_FOUND, "Versão de Handoff não encontrada.")
            .into_response(),
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, &error).into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

async fn list_work_task_handoffs(Path(id): Path<i64>) -> Response {
    match tokio::task::spawn_blocking(move || crate::ant_hat::list_handoffs(id)).await {
        Ok(Ok(handoffs)) => (
            StatusCode::OK,
            Json(json!({"success":true,"handoffs":handoffs})),
        )
            .into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível consultar os handoffs.",
        )
        .into_response(),
    }
}

async fn get_work_task_status_history(Path(id): Path<i64>) -> Response {
    match tokio::task::spawn_blocking(move || crate::ant_hat::status_history(id)).await {
        Ok(Ok(history)) => (
            StatusCode::OK,
            Json(json!({"success":true,"history":history})),
        )
            .into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível consultar o histórico da tarefa.",
        )
        .into_response(),
    }
}

async fn get_work_task_packet(
    Extension(system_state): Extension<SharedSystemConfig>,
    Path(id): Path<i64>,
) -> Response {
    let workspace = current_folder(&system_state).await;
    match tokio::task::spawn_blocking(move || {
        crate::ant_hat::context_packet_with_workspace(id, workspace.as_deref())
    })
    .await
    {
        Ok(Ok(packet)) => (StatusCode::OK, Json(packet)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::NOT_FOUND, &error).into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível montar o pacote da tarefa.",
        )
        .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct ProviderConnectionInput {
    id: Option<i64>,
    name: String,
    provider: String,
    kind: String,
    base_url: String,
    #[serde(default)]
    model: String,
    #[serde(default = "default_access_tier")]
    access_tier: String,
    #[serde(default = "default_enabled")]
    enabled: bool,
    #[serde(default)]
    priority: i32,
    #[serde(default)]
    api_key: Option<String>,
}

fn default_access_tier() -> String {
    "unknown".to_string()
}
fn default_enabled() -> bool {
    true
}

static PROVIDER_SECRET_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn read_provider_secrets() -> Result<std::collections::HashMap<String, String>, String> {
    match tokio::fs::read_to_string(crate::storage::paths::data_file("grifo-secrets.json")).await {
        Ok(data) => {
            serde_json::from_str(&data).map_err(|_| "Arquivo de segredos inválido.".to_string())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(std::collections::HashMap::new())
        }
        Err(_) => Err("Não foi possível ler o arquivo de segredos.".to_string()),
    }
}

async fn write_provider_secrets(
    secrets: &std::collections::HashMap<String, String>,
) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(secrets)
        .map_err(|_| "Não foi possível serializar segredos.".to_string())?;
    let temporary = crate::storage::paths::data_file("grifo-secrets.json.tmp");
    let destination = crate::storage::paths::data_file("grifo-secrets.json");
    tokio::fs::write(&temporary, data)
        .await
        .map_err(|_| "Não foi possível gravar segredos.".to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600))
            .await
            .map_err(|_| "Não foi possível proteger o arquivo de segredos.".to_string())?;
    }
    tokio::fs::rename(temporary, destination)
        .await
        .map_err(|_| "Não foi possível substituir o arquivo de segredos.".to_string())
}

fn valid_provider_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn provider_public(
    record: &crate::intelligence::providers::store::ProviderConnectionRecord,
    api_key_set: bool,
) -> Value {
    json!({
        "id": record.id, "name": record.name, "provider": record.provider,
        "kind": record.kind, "base_url": record.base_url, "model": record.model,
        "access_tier": record.access_tier, "enabled": record.enabled,
        "priority": record.priority, "api_key_set": api_key_set
    })
}

async fn list_providers() -> Response {
    let _guard = PROVIDER_SECRET_LOCK.lock().await;
    let secrets = match read_provider_secrets().await {
        Ok(value) => value,
        Err(error) => {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, error).into_response()
        }
    };
    match tokio::task::spawn_blocking(
        crate::intelligence::providers::store::list_provider_connections,
    )
    .await
    {
        Ok(Ok(records)) => {
            let items: Vec<Value> = records
                .iter()
                .map(|record| provider_public(record, secrets.contains_key(&record.secret_ref)))
                .collect();
            (
                StatusCode::OK,
                Json(json!({"success":true,"providers":items})),
            )
                .into_response()
        }
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível listar provedores.",
        )
        .into_response(),
    }
}

async fn save_provider(Json(mut input): Json<ProviderConnectionInput>) -> Response {
    input.name = input.name.trim().to_string();
    input.provider = input.provider.trim().to_lowercase();
    input.kind = input.kind.trim().to_lowercase();
    input.base_url = input.base_url.trim().trim_end_matches('/').to_string();
    input.model = input.model.trim().to_string();
    input.access_tier = input.access_tier.trim().to_lowercase();

    if input.name.is_empty() || input.name.len() > 100 || !valid_provider_slug(&input.provider) {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Informe nome e identificador válidos para o provedor.",
        )
        .into_response();
    }
    if !matches!(input.kind.as_str(), "direct" | "aggregator" | "local") {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Tipo inválido: use direct, aggregator ou local.",
        )
        .into_response();
    }
    if !matches!(input.access_tier.as_str(), "free" | "paid" | "unknown") {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Acesso inválido: use free, paid ou unknown.",
        )
        .into_response();
    }
    let parsed_url = match reqwest::Url::parse(&input.base_url) {
        Ok(url) => url,
        Err(_) => {
            return error_response(StatusCode::BAD_REQUEST, "Endereço do provedor inválido.")
                .into_response()
        }
    };
    let local_http = parsed_url.scheme() == "http"
        && matches!(
            parsed_url.host_str(),
            Some("localhost") | Some("127.0.0.1") | Some("::1")
        );
    if parsed_url.scheme() != "https" && !local_http {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Use HTTPS; HTTP só é permitido para localhost.",
        )
        .into_response();
    }
    if parsed_url.username() != ""
        || parsed_url.password().is_some()
        || parsed_url.query().is_some()
        || parsed_url.fragment().is_some()
    {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Não inclua credenciais, query ou fragmento no endereço.",
        )
        .into_response();
    }
    if input.base_url.len() > 500
        || input.model.len() > 200
        || input.api_key.as_ref().is_some_and(|key| key.len() > 4096)
    {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Endereço, modelo ou credencial muito longos.",
        )
        .into_response();
    }

    let _guard = PROVIDER_SECRET_LOCK.lock().await;
    let mut secrets = match read_provider_secrets().await {
        Ok(value) => value,
        Err(error) => {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, error).into_response()
        }
    };
    let secret_ref = input
        .id
        .map(|id| format!("provider:{id}"))
        .unwrap_or_default();
    let existing_secret = if input.id.is_some() {
        secrets.get(&secret_ref).cloned()
    } else {
        None
    };
    let supplied_key = input.api_key.take().unwrap_or_default();
    let key = if supplied_key.trim().is_empty() {
        existing_secret
    } else {
        Some(supplied_key.trim().to_string())
    };

    let secret_ref_for_db = if input.id.is_some() {
        secret_ref.clone()
    } else {
        String::new()
    };
    let saved_id = match tokio::task::spawn_blocking(move || {
        crate::intelligence::providers::store::save_provider_connection(
            input.id,
            &input.name,
            &input.provider,
            &input.kind,
            &input.base_url,
            &input.model,
            &input.access_tier,
            input.enabled,
            input.priority,
            &secret_ref_for_db,
        )
    })
    .await
    {
        Ok(Ok(id)) => id,
        _ => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Não foi possível salvar a conexão.",
            )
            .into_response()
        }
    };

    let final_ref = format!("provider:{saved_id}");
    let ref_for_db = final_ref.clone();
    match tokio::task::spawn_blocking(move || {
        crate::intelligence::providers::store::set_provider_secret_ref(saved_id, &ref_for_db)
    })
    .await
    {
        Ok(Ok(())) => {}
        _ => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Não foi possível associar a credencial à conexão.",
            )
            .into_response()
        }
    }
    if let Some(key) = key {
        secrets.insert(final_ref.clone(), key);
    } else {
        secrets.remove(&final_ref);
    }
    if let Err(error) = write_provider_secrets(&secrets).await {
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Conexão salva, mas não foi possível proteger a credencial: {error}"),
        )
        .into_response();
    }

    let record = match tokio::task::spawn_blocking(
        crate::intelligence::providers::store::list_provider_connections,
    )
    .await
    {
        Ok(Ok(records)) => records.into_iter().find(|record| record.id == saved_id),
        _ => None,
    };
    match record {
        Some(record) => (StatusCode::OK, Json(json!({"success":true,"provider":provider_public(&record, secrets.contains_key(&final_ref))}))).into_response(),
        None => error_response(StatusCode::INTERNAL_SERVER_ERROR, "Conexão salva, mas não foi possível recuperá-la.").into_response(),
    }
}

async fn delete_provider(Path(id): Path<i64>) -> Response {
    let _guard = PROVIDER_SECRET_LOCK.lock().await;
    let deleted = match tokio::task::spawn_blocking(move || {
        crate::intelligence::providers::store::delete_provider_connection(id)
    })
    .await
    {
        Ok(Ok(value)) => value,
        _ => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Não foi possível excluir a conexão.",
            )
            .into_response()
        }
    };
    if !deleted {
        return error_response(StatusCode::NOT_FOUND, "Conexão não encontrada.").into_response();
    }
    let mut secrets = match read_provider_secrets().await {
        Ok(value) => value,
        Err(error) => {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, error).into_response()
        }
    };
    secrets.remove(&format!("provider:{id}"));
    if let Err(error) = write_provider_secrets(&secrets).await {
        return error_response(StatusCode::INTERNAL_SERVER_ERROR, error).into_response();
    }
    (StatusCode::OK, Json(json!({"success":true,"deleted":id}))).into_response()
}

#[derive(Debug, Deserialize)]
struct CreateProjectBody {
    name: String,
    #[serde(default)]
    path: String,
}

#[derive(Debug, Deserialize)]
struct ProjectDirectoryQuery {
    directory: Option<String>,
}
#[derive(Debug, Deserialize)]
struct ProjectFileQuery {
    path: String,
}

async fn projects_list() -> Response {
    match tokio::task::spawn_blocking(crate::system::workspace::projects::list).await {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::INTERNAL_SERVER_ERROR, error).into_response(),
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao consultar projetos.",
        )
        .into_response(),
    }
}

async fn projects_create(
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(body): Json<CreateProjectBody>,
) -> Response {
    let workspace = match current_folder(&system_state).await {
        Some(folder) => folder,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada primeiro.",
            )
            .into_response()
        }
    };
    let name = body.name.trim().to_string();
    let relative = body.path.trim().to_string();
    match tokio::task::spawn_blocking(move || {
        crate::system::workspace::projects::create_under_workspace(&name, &relative, &workspace)
    })
    .await
    {
        Ok(Ok(value)) => (StatusCode::CREATED, Json(value)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
        Err(_) => error_response(StatusCode::INTERNAL_SERVER_ERROR, "Falha ao criar projeto.")
            .into_response(),
    }
}

async fn projects_get(Path(id): Path<i64>) -> Response {
    match tokio::task::spawn_blocking(move || crate::system::workspace::projects::get(id)).await {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::NOT_FOUND, error).into_response(),
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao consultar projeto.",
        )
        .into_response(),
    }
}

async fn projects_refresh(Path(id): Path<i64>) -> Response {
    match tokio::task::spawn_blocking(move || crate::system::workspace::projects::refresh(id)).await
    {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao atualizar projeto.",
        )
        .into_response(),
    }
}

async fn projects_files(
    Path(id): Path<i64>,
    Query(query): Query<ProjectDirectoryQuery>,
) -> Response {
    let directory = query.directory.unwrap_or_default();
    match tokio::task::spawn_blocking(move || {
        crate::system::workspace::projects::files(id, &directory)
    })
    .await
    {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao listar arquivos.",
        )
        .into_response(),
    }
}

async fn projects_file(Path(id): Path<i64>, Query(query): Query<ProjectFileQuery>) -> Response {
    match tokio::task::spawn_blocking(move || {
        crate::system::workspace::projects::read_file(id, &query.path)
    })
    .await
    {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
        Err(_) => error_response(StatusCode::INTERNAL_SERVER_ERROR, "Falha ao ler arquivo.")
            .into_response(),
    }
}

async fn projects_symbols(Path(id): Path<i64>, Query(query): Query<ProjectFileQuery>) -> Response {
    let path = if query.path.trim().is_empty() {
        None
    } else {
        Some(query.path)
    };
    match tokio::task::spawn_blocking(move || {
        crate::system::workspace::projects::read_symbols(id, path.as_deref())
    })
    .await
    {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
        Err(_) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao consultar símbolos.",
        )
        .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct OrchestrationSelectionInput {
    primary_id: Option<i64>,
    #[serde(default)]
    alternative_ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
struct SentinelPowerInput {
    enabled: bool,
}
async fn sentinel_runtime_status() -> Response {
    (
        StatusCode::OK,
        Json(crate::intelligence::runtime::llama::status().await),
    )
        .into_response()
}
async fn sentinel_runtime_power(Json(input): Json<SentinelPowerInput>) -> Response {
    let result = if input.enabled {
        crate::intelligence::runtime::llama::start().await
    } else {
        crate::intelligence::runtime::llama::stop().await
    };
    match result {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => error_response(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}

async fn sentinel_get_settings() -> Response {
    match tokio::task::spawn_blocking(crate::sentinel::load_settings).await {
        Ok(Ok(s)) => (StatusCode::OK, Json(json!({"success":true,"settings":s}))).into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao carregar configurações do Sentinela.",
        )
        .into_response(),
    }
}
async fn sentinel_save_settings(Json(s): Json<crate::sentinel::Settings>) -> Response {
    match tokio::task::spawn_blocking(move || crate::sentinel::save_settings(&s)).await {
        Ok(Ok(())) => sentinel_get_settings().await,
        Ok(Err(e)) => error_response(StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
async fn sentinel_missions() -> Response {
    match tokio::task::spawn_blocking(crate::sentinel::list_missions).await {
        Ok(Ok(v)) => (StatusCode::OK, Json(v)).into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao consultar missões.",
        )
        .into_response(),
    }
}
async fn sentinel_events(Path(id): Path<i64>) -> Response {
    match tokio::task::spawn_blocking(move || crate::sentinel::list_events(id)).await {
        Ok(Ok(v)) => (StatusCode::OK, Json(v)).into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao consultar eventos.",
        )
        .into_response(),
    }
}
async fn sentinel_analyze(Path(id): Path<i64>) -> Response {
    match crate::sentinel::analyze_mission(id).await {
        Ok(v) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => error_response(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}
async fn sentinel_proposals() -> Response {
    match tokio::task::spawn_blocking(crate::sentinel::list_proposals).await {
        Ok(Ok(v)) => (StatusCode::OK, Json(v)).into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao consultar propostas.",
        )
        .into_response(),
    }
}
async fn sentinel_task_continuity(Path(id): Path<i64>) -> Response {
    match tokio::task::spawn_blocking(move || crate::sentinel::task_continuity(id)).await {
        Ok(Ok(v)) => (
            StatusCode::OK,
            Json(json!({"success":true,"task_id":id,"continuity":v})),
        )
            .into_response(),
        Ok(Err(e)) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_orchestration_selection() -> Response {
    match tokio::task::spawn_blocking(crate::intelligence::orchestrator::load).await {
        Ok(Ok(selection)) => (
            StatusCode::OK,
            Json(json!({"success":true,"selection":selection})),
        )
            .into_response(),
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível carregar a seleção global de IAs.",
        )
        .into_response(),
    }
}

async fn save_orchestration_selection(Json(input): Json<OrchestrationSelectionInput>) -> Response {
    if input.alternative_ids.len() > 32 {
        return error_response(
            StatusCode::BAD_REQUEST,
            "O limite é de 32 IAs alternativas.",
        )
        .into_response();
    }
    let records = match tokio::task::spawn_blocking(
        crate::intelligence::providers::store::list_provider_connections,
    )
    .await
    {
        Ok(Ok(records)) => records,
        _ => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Não foi possível consultar as conexões cadastradas.",
            )
            .into_response()
        }
    };
    let exists = |id: i64| {
        records
            .iter()
            .any(|record| record.id == id && record.enabled)
    };
    if input.primary_id.is_some_and(|id| !exists(id)) {
        return error_response(
            StatusCode::BAD_REQUEST,
            "A IA principal precisa ser uma conexão existente e habilitada.",
        )
        .into_response();
    }
    if input.alternative_ids.iter().any(|id| !exists(*id)) {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Todas as IAs alternativas precisam existir e estar habilitadas.",
        )
        .into_response();
    }
    let selection = crate::intelligence::orchestrator::Selection {
        primary_id: input.primary_id,
        alternative_ids: input.alternative_ids,
    };
    match tokio::task::spawn_blocking(move || crate::intelligence::orchestrator::save(&selection))
        .await
    {
        Ok(Ok(())) => get_orchestration_selection().await,
        _ => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível salvar a seleção global de IAs.",
        )
        .into_response(),
    }
}

pub fn create_router(
    config: SharedConfig,
    system_config: SharedSystemConfig,
    scheduler: Arc<crate::core::scheduler::TaskScheduler>,
) -> Router {
    // Prefere ./web (a pasta do projeto onde o servidor roda); se não existir,
    // usa o caminho fixado na compilação.
    let web_directory = if std::path::Path::new("web").is_dir() {
        "web".to_string()
    } else {
        concat!(env!("CARGO_MANIFEST_DIR"), "/web").to_string()
    };

    let task_routes = Router::<SharedConfig>::new()
        .route(
            "/api/tasks",
            get(list_background_tasks).post(submit_background_task),
        )
        .route("/api/tasks/{id}", get(get_background_task))
        .route(
            "/api/work-tasks",
            get(list_work_tasks).post(create_work_task),
        )
        .route("/api/work-tasks/{id}", get(get_work_task))
        .route("/api/work-tasks/{id}/packet", get(get_work_task_packet))
        .route("/api/work-tasks/{id}/context", get(get_work_task_context))
        .route(
            "/api/work-tasks/{id}/handoffs",
            get(list_work_task_handoffs).post(create_work_task_handoff),
        )
        .route(
            "/api/work-tasks/{id}/handoffs/{version}",
            get(get_work_task_handoff_version),
        )
        .route(
            "/api/work-tasks/{id}/handoffs/{version}/render/{format}",
            get(render_work_task_handoff),
        )
        .route(
            "/api/work-tasks/{id}/status",
            axum::routing::put(update_work_task_status),
        )
        .route(
            "/api/work-tasks/{id}/status-history",
            get(get_work_task_status_history),
        )
        .layer(Extension(scheduler));

    Router::new()
        .merge(task_routes)
        .route("/api/config", post(save_config).get(get_config))
        .route("/api/config/folder", post(save_agent_folder))
        .route("/api/providers", get(list_providers).post(save_provider))
        .route(
            "/api/providers/{id}",
            axum::routing::delete(delete_provider),
        )
        .route(
            "/api/orchestration",
            get(get_orchestration_selection).put(save_orchestration_selection),
        )
        .route(
            "/api/sentinel/settings",
            get(sentinel_get_settings).put(sentinel_save_settings),
        )
        .route(
            "/api/sentinel/runtime",
            get(sentinel_runtime_status).post(sentinel_runtime_power),
        )
        .route("/api/sentinel/missions", get(sentinel_missions))
        .route("/api/sentinel/missions/{id}/events", get(sentinel_events))
        .route(
            "/api/sentinel/missions/{id}/analyze",
            post(sentinel_analyze),
        )
        .route("/api/sentinel/proposals", get(sentinel_proposals))
        .route(
            "/api/sentinel/tasks/{id}/continuity",
            get(sentinel_task_continuity),
        )
        .merge(crate::intelligence::providers::catalog::routes())
        .merge(crate::modes::routes::routes())
        .merge(crate::colmeia::routes::routes())
        .route("/api/test", post(test_connection))
        .route("/api/chat", post(crate::intelligence::single::chat))
        .route("/api/history", get(get_history).post(save_history))
        .route(
            "/api/memory/conversations",
            post(archive_project_conversation),
        )
        .route("/api/fs/list", get(fs_list))
        .route("/api/fs/read", get(fs_read))
        .route("/api/fs/write", post(fs_write))
        .route("/api/fs/read-range", get(fs_read_range))
        .route("/api/fs/patch", post(fs_patch))
        .route("/api/projects", get(projects_list).post(projects_create))
        .route("/api/projects/{id}", get(projects_get))
        .route("/api/projects/{id}/refresh", post(projects_refresh))
        .route("/api/projects/{id}/files", get(projects_files))
        .route("/api/projects/{id}/file", get(projects_file))
        .route("/api/projects/{id}/symbols", get(projects_symbols))
        .route("/api/git/{operation}", get(git_inspect))
        .route("/api/git/sync", post(git_sync))
        .route("/api/git/history", get(git_history))
        .route("/api/git/impact", get(git_tree_impact))
        .route("/api/symbols/index", post(symbols_index))
        .route("/api/symbols/impact", get(symbols_impact))
        .route("/api/symbols/changed", get(symbols_changed))
        // Catálogo lógico §: independente dos mapas visuais da Árvore.
        .route("/api/indices", get(indices_list).post(indices_upsert))
        .route("/api/indices/manifest", get(indices_manifest))
        .route("/api/indices/maps/{tree_name}", put(indices_sync_map))
        .route("/api/indices/relations", post(indices_add_relation))
        .route(
            "/api/indices/relations/{id}",
            delete(indices_delete_relation),
        )
        .route("/api/indices/{id}", get(indices_get).delete(indices_delete))
        .route("/api/indices/{id}/files", post(indices_add_file))
        .route("/api/indices/files/{file_id}", delete(indices_delete_file))
        // Árvore: um .sqlite por subprojeto (pasta ./trees)
        .route("/api/trees", get(trees_list).post(trees_create))
        .route(
            "/api/trees/{name}",
            get(trees_get).put(trees_put).delete(trees_delete),
        )
        .route("/api/trees/{name}/rename", post(trees_rename))
        .route("/api/trees/{name}/manifest", get(trees_manifest))
        .route("/api/trees/{name}/analyze", post(trees_analyze))
        .route("/api/trees/{name}/prompt", get(trees_prompt))
        .route("/api/trees/{name}/scan", post(trees_scan))
        // Compatível com os comandos /arvore, /ver-arvore e /ver-funcoes (?tree=nome, padrão "principal")
        .route("/api/tree/scan", post(tree_scan))
        .route("/api/tree/view", get(tree_view))
        .route("/api/tree/manifest", get(tree_manifest))
        .route("/api/tree/functions", get(tree_functions))
        .fallback_service(ServeDir::new(web_directory).append_index_html_on_directories(true))
        .layer(Extension(system_config))
        // Último layer = primeiro a executar: recusa Host/Origin que não sejam o loopback
        // (DNS rebinding e requisições de outros sites) antes de qualquer rota.
        .layer(middleware::from_fn(crate::local_guard::require_loopback))
        .with_state(config)
}

async fn save_config(
    State(state): State<SharedConfig>,
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(mut input): Json<AgentConfig>,
) -> impl IntoResponse {
    // Campo da chave vazio = manter a chave já salva (ela nunca volta para o navegador)
    if input.api_key.trim().is_empty() {
        if let Some(old) = state.read().await.as_ref() {
            if old.provider == input.provider.trim().to_lowercase() {
                input.api_key = old.api_key.clone();
            }
        }
    }
    // A configuração da IA não conhece a pasta autorizada: ela pertence ao módulo Sistema.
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

    // Salvar configuração da IA no arquivo legado, preservando compatibilidade.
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

    let config_path = crate::storage::paths::data_file("grifo-config.json");
    if let Err(error) = tokio::fs::write(&config_path, serialized).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "success": false,
                "message": format!("Erro ao salvar: {}", error)
            })),
        );
    }

    // A config pode conter API Key: só o dono do arquivo lê/escreve (Linux/macOS)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ =
            tokio::fs::set_permissions(&config_path, std::fs::Permissions::from_mode(0o600)).await;
    }

    *state.write().await = Some(config.clone());

    // Somente leitura e só para a resposta: o front-end exibe a pasta ao lado da IA.
    // A config de IA não guarda nem grava a pasta (ela pertence ao módulo Sistema).
    let mut public = config.public();
    public["agent_folder"] = json!(current_folder(&system_state).await.unwrap_or_default());

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "message": "Configurações salvas.",
            "config": public
        })),
    )
}

#[derive(Deserialize)]
struct AgentFolderInput {
    agent_folder: String,
}

/// Salva somente a pasta autorizada, sem validar nem alterar a configuração do provedor.
async fn save_agent_folder(
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(input): Json<AgentFolderInput>,
) -> impl IntoResponse {
    let system_config = match (SystemConfig {
        agent_folder: input.agent_folder,
    })
    .validate()
    {
        Ok(config) => config,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "success": false, "message": error })),
            );
        }
    };

    if let Err(error) = persist_system_config(&system_config).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "success": false, "message": error })),
        );
    }

    *system_state.write().await = Some(system_config.clone());

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "message": "Pasta autorizada salva.",
            "config": system_config.public()
        })),
    )
}

async fn persist_system_config(config: &SystemConfig) -> Result<(), String> {
    let serialized = serde_json::to_vec_pretty(config)
        .map_err(|_| "Erro ao serializar a configuração do Sistema.".to_string())?;
    let path = crate::storage::paths::data_file("grifo-system-config.json");
    tokio::fs::write(&path, serialized)
        .await
        .map_err(|error| format!("Erro ao salvar a configuração do Sistema: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .await
            .map_err(|_| "Não foi possível proteger a configuração do Sistema.".to_string())?;
    }
    Ok(())
}

async fn get_config(
    State(state): State<SharedConfig>,
    Extension(system_state): Extension<SharedSystemConfig>,
) -> impl IntoResponse {
    let folder = current_folder(&system_state).await.unwrap_or_default();
    match state.read().await.as_ref() {
        Some(config) => {
            let mut public = config.public();
            public["agent_folder"] = json!(folder);
            Json(json!({ "success": true, "config": public }))
        }
        None => Json(json!({
            "success": false,
            "message": "Nenhuma configuração de IA carregada.",
            "system": { "agent_folder": folder }
        })),
    }
}

async fn test_connection(State(state): State<SharedConfig>) -> impl IntoResponse {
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

    let url = format!("{}/models", config.base_url.trim_end_matches('/'));

    let mut request = reqwest::Client::new()
        .get(&url)
        .timeout(std::time::Duration::from_secs(10));
    if !config.api_key.trim().is_empty() {
        request = request.bearer_auth(config.api_key.trim());
        if config.provider == "anthropic" {
            request = request
                .header("x-api-key", config.api_key.trim())
                .header("anthropic-version", "2023-06-01");
        }
    }
    let response = match request.send().await {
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
            items
                .iter()
                .filter_map(|item| item["id"].as_str())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "message": format!("Conexão com {} estabelecida!", config.label()),
            "models": models
        })),
    )
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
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

const MAX_READ_BYTES: u64 = filesystem::MAX_FILE_BYTES;

/// Resolve um caminho dentro da pasta autorizada. A política de caminhos é do módulo
/// Sistema (`system::filesystem`); aqui só traduzimos o erro para texto de resposta HTTP.
fn resolve_inside(root: &str, requested: &str) -> Result<PathBuf, String> {
    filesystem::resolve_inside(root, requested).map_err(|error| error.to_string())
}

async fn fs_list(
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(query): Query<PathQuery>,
) -> impl IntoResponse {
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro."),
    };

    let dir = match resolve_inside(&config.agent_folder, query.path.as_deref().unwrap_or("")) {
        Ok(path) => path,
        Err(error) => return error_response(StatusCode::BAD_REQUEST, error),
    };

    let mut reader = match tokio::fs::read_dir(&dir).await {
        Ok(reader) => reader,
        Err(_) => {
            return error_response(StatusCode::BAD_REQUEST, "Não foi possível abrir a pasta.")
        }
    };

    let mut entries: Vec<(String, bool)> = Vec::new();
    while let Ok(Some(entry)) = reader.next_entry().await {
        let is_dir = entry.file_type().await.map(|t| t.is_dir()).unwrap_or(false);
        entries.push((entry.file_name().to_string_lossy().to_string(), is_dir));
    }

    // Pastas primeiro, depois ordem alfabética
    entries.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });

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
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(query): Query<PathQuery>,
) -> impl IntoResponse {
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro."),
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
        Err(_) => {
            return error_response(StatusCode::BAD_REQUEST, "Não foi possível ler o arquivo.")
        }
    };

    if !metadata.is_file() {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Isso não é um arquivo. Use /listar.",
        );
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
struct GitQuery {
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct GitSyncBody {
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct GitHistoryQuery {
    q: Option<String>,
    limit: Option<usize>,
}

async fn git_sync(
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(body): Json<GitSyncBody>,
) -> Response {
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::system::git::sync_history_async(
        config.agent_folder,
        body.limit.unwrap_or(30).clamp(1, 100),
    )
    .await
    {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn git_history(
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(query): Query<GitHistoryQuery>,
) -> Response {
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::system::git::search_history_async(
        config.agent_folder,
        query.q.unwrap_or_default(),
        query.limit.unwrap_or(20).clamp(1, 100),
    )
    .await
    {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn symbols_index(Extension(system_state): Extension<SharedSystemConfig>) -> Response {
    let config = match system_state.read().await.clone() {
        Some(c) => c,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::system::symbols::index_async(config.agent_folder).await {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct SymbolImpactQuery {
    path: String,
}

#[derive(Debug, Deserialize)]
struct ChangedSymbolsQuery {
    path: String,
}

async fn symbols_changed(
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(query): Query<ChangedSymbolsQuery>,
) -> Response {
    let config = match system_state.read().await.clone() {
        Some(c) => c,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::system::symbols::changed_symbols_async(config.agent_folder, query.path).await {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn symbols_impact(
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(query): Query<SymbolImpactQuery>,
) -> Response {
    let config = match system_state.read().await.clone() {
        Some(c) => c,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::system::symbols::impact_async(config.agent_folder, query.path).await {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn git_tree_impact(
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(query): Query<GitHistoryQuery>,
) -> Response {
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::octopus_hat::git_impact::impact_map_async(
        config.agent_folder,
        query.q.unwrap_or_default(),
        query.limit.unwrap_or(10).clamp(1, 30),
    )
    .await
    {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

async fn git_inspect(
    Extension(system_state): Extension<SharedSystemConfig>,
    Path(operation): Path<String>,
    Query(query): Query<GitQuery>,
) -> Response {
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::system::git::inspect_async(
        config.agent_folder,
        operation,
        query.limit.unwrap_or(10),
    )
    .await
    {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(error) => error_response(StatusCode::BAD_REQUEST, error).into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct RangeQuery {
    path: Option<String>,
    start: Option<usize>,
    end: Option<usize>,
}

async fn fs_read_range(
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(query): Query<RangeQuery>,
) -> impl IntoResponse {
    let config = match system_state.read().await.clone() {
        Some(c) => c,
        None => return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro."),
    };
    let requested = query.path.unwrap_or_default();
    if requested.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "Informe o caminho do arquivo.");
    }
    let file = match resolve_inside(&config.agent_folder, &requested) {
        Ok(p) => p,
        Err(e) => return error_response(StatusCode::BAD_REQUEST, e),
    };
    let metadata = match tokio::fs::metadata(&file).await {
        Ok(m) if m.is_file() => m,
        _ => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "O caminho não é um arquivo existente.",
            )
        }
    };
    if metadata.len() > MAX_READ_BYTES {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Arquivo grande demais (limite de 200 KB).",
        );
    }
    let content = match tokio::fs::read_to_string(&file).await {
        Ok(c) => c,
        Err(_) => {
            return error_response(StatusCode::BAD_REQUEST, "Arquivo não textual ou não UTF-8.")
        }
    };
    let total = content.lines().count();
    let start = query.start.unwrap_or(1).max(1);
    let end = query
        .end
        .unwrap_or(start.saturating_add(79))
        .min(total.max(1));
    if end < start || end - start > 500 {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Intervalo inválido (máximo de 501 linhas).",
        );
    }
    let excerpt = content
        .lines()
        .skip(start - 1)
        .take(end - start + 1)
        .collect::<Vec<_>>()
        .join("\n");
    (
        StatusCode::OK,
        Json(
            json!({"success":true,"path":file.to_string_lossy(),"start":start,"end":end,"total_lines":total,"sha256":sha256_hex(content.as_bytes()),"content":excerpt}),
        ),
    )
}

#[derive(Debug, Deserialize)]
struct PatchBody {
    path: String,
    expected: String,
    replacement: String,
    expected_hash: String,
    #[serde(default)]
    write: bool,
}

async fn fs_patch(
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(body): Json<PatchBody>,
) -> impl IntoResponse {
    if !body.write {
        return error_response(
            StatusCode::FORBIDDEN,
            "A escrita de arquivos está desligada nas configurações.",
        );
    }
    if body.expected.is_empty() || body.expected.len() > 100_000 || body.replacement.len() > 100_000
    {
        return error_response(StatusCode::BAD_REQUEST, "Trecho inválido ou grande demais.");
    }
    let config = match system_state.read().await.clone() {
        Some(c) => c,
        None => return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro."),
    };
    let file = match resolve_inside(&config.agent_folder, &body.path) {
        Ok(p) => p,
        Err(e) => return error_response(StatusCode::BAD_REQUEST, e),
    };
    let metadata = match tokio::fs::metadata(&file).await {
        Ok(m) if m.is_file() => m,
        _ => return error_response(StatusCode::BAD_REQUEST, "O arquivo precisa existir."),
    };
    if metadata.len() > MAX_READ_BYTES {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Arquivo grande demais (limite de 200 KB).",
        );
    }
    let original = match tokio::fs::read_to_string(&file).await {
        Ok(c) => c,
        Err(_) => {
            return error_response(StatusCode::BAD_REQUEST, "Arquivo não textual ou não UTF-8.")
        }
    };
    if body.expected_hash.trim().is_empty() {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Informe expected_hash (SHA-256 do arquivo lido).",
        );
    }
    let current_hash = sha256_hex(original.as_bytes());
    if current_hash != body.expected_hash {
        return error_response(
            StatusCode::CONFLICT,
            "Conflito: o arquivo mudou desde a leitura. Leia novamente antes de aplicar o patch.",
        );
    }
    let count = original.matches(&body.expected).count();
    if count != 1 {
        return error_response(
            StatusCode::CONFLICT,
            format!(
                "Patch não aplicado: trecho encontrado {} vezes; esperado exatamente 1.",
                count
            ),
        );
    }
    let updated = original.replacen(&body.expected, &body.replacement, 1);
    if updated.len() as u64 > MAX_READ_BYTES {
        return error_response(
            StatusCode::BAD_REQUEST,
            "O resultado ultrapassa o limite de 200 KB.",
        );
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let backup = format!("{}.bak.{}", file.to_string_lossy(), stamp);
    if let Err(e) = tokio::fs::copy(&file, &backup).await {
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Falha no backup: {}", e),
        );
    }
    let current = match tokio::fs::read(&file).await {
        Ok(bytes) => bytes,
        Err(e) => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Falha ao revalidar arquivo: {}", e),
            )
        }
    };
    if sha256_hex(&current) != body.expected_hash {
        return error_response(
            StatusCode::CONFLICT,
            format!(
                "Conflito: arquivo alterado durante a operação. Backup preservado em {}.",
                backup
            ),
        );
    }
    let temp = file.with_extension(format!("grifo-tmp-{}", stamp));
    if let Err(e) = tokio::fs::write(&temp, updated.as_bytes()).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Falha ao preparar patch: {}", e),
        );
    }
    if let Err(e) = tokio::fs::set_permissions(&temp, metadata.permissions()).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Falha ao preservar permissões: {}", e),
        );
    }
    if let Err(e) = tokio::fs::rename(&temp, &file).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Falha ao substituir arquivo: {}", e),
        );
    }
    (
        StatusCode::OK,
        Json(
            json!({"success":true,"path":file.to_string_lossy(),"backup":backup,"replacements":1,"sha256_before":body.expected_hash,"sha256_after":sha256_hex(updated.as_bytes()),"message":"Patch aplicado; o restante do arquivo foi preservado."}),
        ),
    )
}

#[derive(Debug, Deserialize)]
struct HistoryPayload {
    messages: Vec<crate::intelligence::single::ChatMessage>,
}

async fn get_history() -> axum::response::Response {
    let loaded = tokio::task::spawn_blocking(crate::database::load_history).await;
    let loaded = match loaded {
        Ok(result) => result,
        Err(error) => {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
                .into_response()
        }
    };
    match loaded {
        Ok(messages) => (
            StatusCode::OK,
            Json(json!({"success": true, "messages": messages})),
        )
            .into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

async fn save_history(Json(input): Json<HistoryPayload>) -> impl IntoResponse {
    let messages: Vec<(String, String)> = input
        .messages
        .into_iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .map(|m| (m.role, m.content))
        .collect();
    let saved =
        tokio::task::spawn_blocking(move || crate::database::replace_history(&messages)).await;
    let saved = match saved {
        Ok(result) => result,
        Err(error) => {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
                .into_response()
        }
    };
    match saved {
        Ok(()) => (StatusCode::OK, Json(json!({"success": true}))).into_response(),
        Err(error) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

// ==========================================================
// Árvore (módulo tree.rs): um .sqlite por subprojeto
// ==========================================================

#[derive(Deserialize)]
struct NameBody {
    name: String,
}
#[derive(Deserialize)]
struct RenameBody {
    to: String,
}
#[derive(Deserialize)]
struct TreeQuery {
    tree: Option<String>,
    path: Option<String>,
}

fn tree_name(q: &Option<String>) -> String {
    q.clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "principal".to_string())
}

/// Roda a tarefa de banco fora do loop async e monta a resposta JSON.
async fn run(f: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Response {
    match tokio::task::spawn_blocking(f).await {
        Ok(Ok(mut v)) => {
            v["success"] = json!(true);
            (StatusCode::OK, Json(v)).into_response()
        }
        Ok(Err(e)) => error_response(StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn indices_list(Query(q): Query<crate::indices::IndexListQuery>) -> Response {
    run(move || crate::indices::list(q.project.as_deref(), q.q.as_deref())).await
}
async fn indices_upsert(Json(input): Json<crate::indices::IndexUpsertInput>) -> Response {
    run(move || crate::indices::upsert(input)).await
}
async fn indices_add_file(
    Path(id): Path<i64>,
    Json(input): Json<crate::indices::IndexFileInput>,
) -> Response {
    run(move || crate::indices::add_file(id, input)).await
}
async fn indices_delete_file(Path(file_id): Path<i64>) -> Response {
    run(move || crate::indices::delete_file(file_id)).await
}
async fn indices_manifest(Query(q): Query<crate::indices::IndexListQuery>) -> Response {
    run(move || {
        let p = q
            .project
            .as_deref()
            .ok_or_else(|| "Informe project.".to_string())?;
        Ok(json!({"manifest":crate::indices::manifest(p)?}))
    })
    .await
}
async fn indices_sync_map(
    Path(tree_name): Path<String>,
    Json(input): Json<crate::indices::IndexMapSyncInput>,
) -> Response {
    run(move || crate::indices::sync_map(&tree_name, input)).await
}
async fn indices_get(Path(id): Path<i64>) -> Response {
    run(move || crate::indices::get(id)).await
}
async fn indices_delete(Path(id): Path<i64>) -> Response {
    run(move || crate::indices::delete(id)).await
}
async fn indices_add_relation(Json(input): Json<crate::indices::IndexRelationInput>) -> Response {
    run(move || crate::indices::add_relation(input)).await
}
async fn indices_delete_relation(Path(id): Path<i64>) -> Response {
    run(move || crate::indices::delete_relation(id)).await
}

async fn trees_list() -> Response {
    run(tree::list).await
}
async fn trees_create(Json(b): Json<NameBody>) -> Response {
    run(move || tree::create(&b.name)).await
}
async fn trees_get(Path(name): Path<String>) -> Response {
    run(move || tree::load(&name)).await
}
async fn trees_put(Path(name): Path<String>, Json(g): Json<tree::Graph>) -> Response {
    run(move || tree::save(&name, &g)).await
}
async fn trees_delete(Path(name): Path<String>) -> Response {
    run(move || tree::delete(&name)).await
}
async fn trees_rename(Path(name): Path<String>, Json(b): Json<RenameBody>) -> Response {
    run(move || tree::rename(&name, &b.to)).await
}

/// Varre a pasta autorizada (ou uma subpasta dela) e grava no .sqlite do subprojeto.
async fn scan_into(
    system_state: SharedSystemConfig,
    name: String,
    sub: Option<String>,
) -> Response {
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Pasta autorizada do sistema não configurada.",
            )
            .into_response()
        }
    };
    let root = match resolve_inside(&config.agent_folder, sub.as_deref().unwrap_or("")) {
        Ok(p) => p,
        Err(e) => return error_response(StatusCode::BAD_REQUEST, e).into_response(),
    };
    run(move || tree::scan(&name, &root)).await
}
async fn trees_scan(
    Extension(system_state): Extension<SharedSystemConfig>,
    Path(name): Path<String>,
    Query(q): Query<TreeQuery>,
) -> Response {
    scan_into(system_state, name, q.path).await
}
async fn tree_scan(
    Extension(system_state): Extension<SharedSystemConfig>,
    Query(q): Query<TreeQuery>,
) -> Response {
    scan_into(system_state, tree_name(&q.tree), q.path).await
}
async fn tree_view(Query(q): Query<TreeQuery>) -> Response {
    let name = tree_name(&q.tree);
    run(move || Ok(json!({ "tree": tree::load(&name)? }))).await
}
async fn tree_functions(Query(q): Query<TreeQuery>) -> Response {
    let (name, file) = (tree_name(&q.tree), q.path.unwrap_or_default());
    run(move || tree::functions(&name, &file)).await
}

async fn trees_manifest(Path(name): Path<String>) -> Response {
    run(move || tree::manifest(&name)).await
}
async fn tree_manifest(Query(q): Query<TreeQuery>) -> Response {
    let name = tree_name(&q.tree);
    run(move || tree::manifest(&name)).await
}

// ==========================================================
// Gravação de arquivo (Yoagent: IA analisa e muda um arquivo)
// Só sobrescreve arquivo que já existe, dentro da pasta autorizada,
// e sempre guarda uma cópia <arquivo>.bak antes.
// ==========================================================

#[derive(Deserialize)]
struct WriteBody {
    path: String,
    content: String,
    #[serde(default)]
    write: bool,
    /// SHA-256 do arquivo como foi lido. Opcional por compatibilidade: quando informado,
    /// a gravação só acontece se o arquivo ainda for exatamente aquele (evita sobrescrever
    /// alterações feitas depois da leitura).
    #[serde(default)]
    expected_hash: Option<String>,
}

async fn fs_write(
    Extension(system_state): Extension<SharedSystemConfig>,
    Json(body): Json<WriteBody>,
) -> impl IntoResponse {
    if !body.write {
        return error_response(
            StatusCode::FORBIDDEN,
            "A escrita de arquivos está desligada nas configurações.",
        );
    }
    let config = match system_state.read().await.clone() {
        Some(config) => config,
        None => return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro."),
    };
    if body.content.len() as u64 > MAX_READ_BYTES {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Conteúdo grande demais (limite de 200 KB).",
        );
    }
    let file = match resolve_inside(&config.agent_folder, &body.path) {
        Ok(path) => path,
        Err(error) => return error_response(StatusCode::BAD_REQUEST, error),
    };
    match tokio::fs::metadata(&file).await {
        Ok(m) if m.is_file() => {}
        _ => return error_response(StatusCode::BAD_REQUEST, "O arquivo precisa existir."),
    }
    let metadata = match tokio::fs::metadata(&file).await {
        Ok(m) => m,
        Err(error) => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Não consegui consultar o arquivo: {}", error),
            )
        }
    };
    if let Some(expected) = body
        .expected_hash
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty())
    {
        let current = match tokio::fs::read(&file).await {
            Ok(bytes) => bytes,
            Err(error) => {
                return error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Não consegui ler o arquivo para conferir o hash: {}", error),
                )
            }
        };
        if !sha256_hex(&current).eq_ignore_ascii_case(expected) {
            return error_response(
                StatusCode::CONFLICT,
                "Conflito: o arquivo mudou desde a leitura. Leia novamente antes de gravar.",
            );
        }
    }
    let backup = format!("{}.bak", file.to_string_lossy());
    if let Err(error) = tokio::fs::copy(&file, &backup).await {
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Não consegui criar o backup: {}", error),
        );
    }
    // Gravação atômica: escreve em um temporário ao lado e troca por rename. Se o processo
    // cair no meio, o arquivo original continua íntegro (nunca fica truncado).
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp = file.with_extension(format!("grifo-tmp-{}", stamp));
    if let Err(error) = tokio::fs::write(&temp, body.content.as_bytes()).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Erro ao gravar: {}", error),
        );
    }
    if let Err(error) = tokio::fs::set_permissions(&temp, metadata.permissions()).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Falha ao preservar permissões: {}", error),
        );
    }
    if let Err(error) = tokio::fs::rename(&temp, &file).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Falha ao substituir arquivo: {}", error),
        );
    }
    (
        StatusCode::OK,
        Json(json!({ "success": true, "path": file.to_string_lossy(), "backup": backup })),
    )
}

// ==========================================================
// Análise de um arquivo pela IA: só as DECLARAÇÕES das funções
// (assinatura + resumo curto), gravadas no .sqlite do subprojeto.
// ==========================================================

#[derive(Deserialize)]
struct AnalyzeBody {
    node_id: i64,
    path: String,
}

const ANALYZE_SYSTEM: &str = "Você analisa código-fonte. Liste SOMENTE as funções e métodos declarados no arquivo, \
uma por linha, neste formato exato:\nassinatura — resumo de até 10 palavras\n\
Regras: escreva apenas a assinatura (sem corpo, sem código); não explique nada; \
não use markdown, numeração nem marcadores. Se não houver funções, responda apenas: (nenhuma função)";

async fn trees_analyze(
    State(state): State<SharedConfig>,
    Extension(system_state): Extension<SharedSystemConfig>,
    Path(name): Path<String>,
    Json(body): Json<AnalyzeBody>,
) -> Response {
    // A análise usa duas capacidades independentes: a IA (config de modelo) e o Sistema (pasta).
    let config = match state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Salve as configurações da IA primeiro.",
            )
            .into_response()
        }
    };
    let folder = match current_folder(&system_state).await {
        Some(folder) => folder,
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada primeiro.",
            )
            .into_response()
        }
    };
    if body.path.trim().is_empty() {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Informe o local e o nome do arquivo.",
        )
        .into_response();
    }
    let file = match resolve_inside(&folder, &body.path) {
        Ok(path) => path,
        Err(error) => return error_response(StatusCode::BAD_REQUEST, error).into_response(),
    };
    let size = match tokio::fs::metadata(&file).await {
        Ok(m) if m.is_file() => m.len(),
        _ => {
            return error_response(StatusCode::BAD_REQUEST, "Isso não é um arquivo que exista.")
                .into_response()
        }
    };
    if size > MAX_READ_BYTES {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Arquivo grande demais (limite de 200 KB).",
        )
        .into_response();
    }
    let content = match tokio::fs::read_to_string(&file).await {
        Ok(text) => text,
        Err(_) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "O arquivo não é texto (ou não está em UTF-8).",
            )
            .into_response()
        }
    };
    let file_name = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let node_id = body.node_id;

    // Modelos pequenos têm contexto curto: o arquivo vai em PARTES que cabem no contexto.
    // Começa supondo 4096 tokens; se o servidor reclamar, lê o tamanho real da mensagem e refaz.
    let mut ctx: usize = 4096;
    let mut retried = false;
    loop {
        let (parts, cut) = split_for_context(&content, ctx);
        if parts.is_empty() {
            return error_response(StatusCode::BAD_REQUEST, "O arquivo está vazio.")
                .into_response();
        }
        let mut answers = String::new();
        let mut failure: Option<String> = None;
        for (i, part) in parts.iter().enumerate() {
            let user = format!(
                "Arquivo: {} (parte {} de {})\n\n```\n{}\n```",
                file_name,
                i + 1,
                parts.len(),
                part
            );
            match crate::intelligence::llm::complete(
                &config,
                ANALYZE_SYSTEM,
                &user,
                out_tokens(ctx),
            )
            .await
            {
                Ok(text) => {
                    answers.push_str(&text);
                    answers.push('\n');
                }
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }
        match failure {
            None => {
                return run(move || {
                    let mut result = tree::apply_analysis(&name, node_id, &answers)?;
                    result["truncated"] = json!(cut);
                    Ok(result)
                })
                .await;
            }
            Some(error) => {
                if !retried {
                    if let Some(real) = context_from_error(&error) {
                        if real < ctx {
                            ctx = real;
                            retried = true;
                            continue;
                        }
                    }
                }
                let hint = if error.to_lowercase().contains("context size") {
                    " Dica: reinicie o Llamafile com um contexto maior (opção -c 4096 ou mais)."
                } else {
                    ""
                };
                return error_response(StatusCode::BAD_GATEWAY, format!("{}{}", error, hint))
                    .into_response();
            }
        }
    }
}

fn out_tokens(ctx: usize) -> u32 {
    (ctx / 4).clamp(128, 1200) as u32
}

/// Divide o texto em partes que cabem no contexto (código ≈ 2,5 caracteres por token).
/// Devolve as partes (no máximo 10) e se sobrou arquivo sem analisar.
fn split_for_context(text: &str, ctx: usize) -> (Vec<String>, bool) {
    const MAX_PARTS: usize = 10;
    let budget = ctx.saturating_sub(out_tokens(ctx) as usize + 300);
    let max_chars = (budget * 5 / 2).max(400);
    let mut parts: Vec<String> = vec![];
    let mut cur = String::new();
    for raw in text.lines() {
        let mut line = raw.to_string();
        while line.len() > max_chars {
            let head: String = line.chars().take(max_chars).collect();
            let rest: String = line.chars().skip(max_chars).collect();
            if !cur.is_empty() {
                parts.push(std::mem::take(&mut cur));
            }
            parts.push(head);
            line = rest;
        }
        if !cur.is_empty() && cur.len() + line.len() + 1 > max_chars {
            parts.push(std::mem::take(&mut cur));
        }
        cur.push_str(&line);
        cur.push('\n');
    }
    if !cur.trim().is_empty() {
        parts.push(cur);
    }
    let cut = parts.len() > MAX_PARTS;
    parts.truncate(MAX_PARTS);
    (parts, cut)
}

/// Lê o tamanho real do contexto da mensagem de erro do servidor:
/// "Context size: 1.024" ou "available context size (1024 tokens)".
fn context_from_error(error: &str) -> Option<usize> {
    let low = error.to_lowercase();
    for key in ["context size:", "context size ("] {
        if let Some(at) = low.rfind(key) {
            if let Some(tail) = error.get(at + key.len()..) {
                let digits: String = tail
                    .chars()
                    .skip_while(|c| !c.is_ascii_digit())
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
                    .filter(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(n) = digits.parse::<usize>() {
                    return Some(n);
                }
            }
        }
    }
    None
}

// ==========================================================
// SendSqlite: prompt de contexto de uma árvore (e dos seus subprojetos)
// ==========================================================

#[derive(Deserialize)]
struct PromptQuery {
    goal: Option<String>,
    /// "0" = só esta árvore; qualquer outro valor = inclui os subprojetos vinculados
    sub: Option<String>,
}

async fn trees_prompt(Path(name): Path<String>, Query(q): Query<PromptQuery>) -> Response {
    let goal: String = q.goal.unwrap_or_default().chars().take(4000).collect();
    let with_sub = q.sub.as_deref() != Some("0");
    run(move || tree::prompt(&name, &goal, with_sub)).await
}

#[cfg(test)]
mod fs_write_tests {
    use super::*;
    use tokio::sync::RwLock;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "grifo-fs-write-{}-{}-{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn state(folder: &std::path::Path) -> SharedSystemConfig {
        Arc::new(RwLock::new(Some(SystemConfig {
            agent_folder: folder.to_string_lossy().into(),
        })))
    }

    async fn call(
        folder: &std::path::Path,
        path: &str,
        content: &str,
        write: bool,
        expected_hash: Option<String>,
    ) -> StatusCode {
        let response = fs_write(
            Extension(state(folder)),
            Json(WriteBody {
                path: path.into(),
                content: content.into(),
                write,
                expected_hash,
            }),
        )
        .await
        .into_response();
        response.status()
    }

    #[tokio::test]
    async fn writes_atomically_and_keeps_backup() {
        let dir = scratch("ok");
        let file = dir.join("a.txt");
        std::fs::write(&file, "antigo").unwrap();

        assert_eq!(
            call(&dir, "a.txt", "novo", true, None).await,
            StatusCode::OK
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "novo");
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt.bak")).unwrap(),
            "antigo"
        );
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains("grifo-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "não pode sobrar arquivo temporário");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn expected_hash_detects_concurrent_change() {
        let dir = scratch("hash");
        let file = dir.join("b.txt");
        std::fs::write(&file, "lido").unwrap();
        let hash = sha256_hex(b"lido");

        // Alguém altera o arquivo depois da leitura.
        std::fs::write(&file, "alterado por outro").unwrap();
        assert_eq!(
            call(&dir, "b.txt", "meu texto", true, Some(hash.clone())).await,
            StatusCode::CONFLICT
        );
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "alterado por outro"
        );

        // Com o hash correto, grava.
        let fresh = sha256_hex(b"alterado por outro");
        assert_eq!(
            call(&dir, "b.txt", "meu texto", true, Some(fresh)).await,
            StatusCode::OK
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "meu texto");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn refuses_when_write_off_and_outside_root() {
        let dir = scratch("deny");
        let outside = scratch("outside");
        std::fs::write(dir.join("c.txt"), "x").unwrap();
        std::fs::write(outside.join("segredo.txt"), "intocável").unwrap();

        assert_eq!(
            call(&dir, "c.txt", "y", false, None).await,
            StatusCode::FORBIDDEN
        );
        let escape = format!(
            "../{}/segredo.txt",
            outside.file_name().unwrap().to_string_lossy()
        );
        assert_eq!(
            call(&dir, &escape, "hack", true, None).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            std::fs::read_to_string(outside.join("segredo.txt")).unwrap(),
            "intocável"
        );
        assert_eq!(std::fs::read_to_string(dir.join("c.txt")).unwrap(), "x");
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&outside).unwrap();
    }
}
