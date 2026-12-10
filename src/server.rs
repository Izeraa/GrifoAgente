use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};

use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::services::ServeDir;

use crate::config::{AgentConfig, SystemConfig};
use crate::tree;

pub type SharedConfig = Arc<RwLock<Option<AgentConfig>>>;
pub type SharedSystemConfig = Arc<RwLock<Option<SystemConfig>>>;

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
            error_response(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()).into_response()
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
    State(state): State<SharedConfig>,
    Json(body): Json<ArchiveConversationBody>,
) -> Response {
    let workspace = match state.read().await.as_ref() {
        Some(config) => config.agent_folder.clone(),
        None => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "Configure a pasta autorizada do sistema primeiro.",
            )
            .into_response()
        }
    };
    match crate::git::sync_history_async(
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
    match crate::git::search_history_async(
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
    match crate::symbols::index_async(config.agent_folder).await {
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
    match crate::symbols::changed_symbols_async(config.agent_folder, query.path).await {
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
    match crate::symbols::impact_async(config.agent_folder, query.path).await {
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
    match crate::git::inspect_async(config.agent_folder, operation, query.limit.unwrap_or(10)).await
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
    messages: Vec<crate::runner::ChatMessage>,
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
    let backup = format!("{}.bak", file.to_string_lossy());
    if let Err(error) = tokio::fs::copy(&file, &backup).await {
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Não consegui criar o backup: {}", error),
        );
    }
    if let Err(error) = tokio::fs::write(&file, &body.content).await {
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Erro ao gravar: {}", error),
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
    Path(name): Path<String>,
    Json(body): Json<AnalyzeBody>,
) -> Response {
    let config = match state.read().await.clone() {
        Some(config) => config,
        None => {
            return error_response(StatusCode::BAD_REQUEST, "Salve as configurações primeiro.")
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
    let file = match resolve_inside(&config.agent_folder, &body.path) {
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
            match crate::llm::complete(&config, ANALYZE_SYSTEM, &user, out_tokens(ctx)).await {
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
