//! Rotas HTTP dos modos DIF e LEGO. Toda leitura/escrita de arquivos passa pela pasta
//! autorizada do Sistema; a escrita segue o mesmo padrão das rotas `/api/fs/*`.

use axum::{
    extract::{Extension, Path, Query},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{dif, lego};
use crate::intelligence::config::SharedConfig;
use crate::system::config::{current_folder, SharedSystemConfig};

pub fn routes() -> Router<SharedConfig> {
    Router::<SharedConfig>::new()
        .route("/api/dif/map", get(dif_map))
        .route("/api/dif/apply", post(dif_apply))
        .route("/api/lego", get(lego_list))
        .route("/api/lego/{name}/map", get(lego_map))
        .route("/api/lego/{name}/blocks/{id}", get(lego_block))
        .route("/api/lego/{name}/edit", post(lego_edit))
}

fn fail(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(json!({ "success": false, "error": message.into() })),
    )
        .into_response()
}

async fn folder_of(state: &SharedSystemConfig) -> Result<std::path::PathBuf, &'static str> {
    current_folder(state)
        .await
        .map(std::path::PathBuf::from)
        .ok_or("Salve a pasta autorizada primeiro.")
}

async fn run(job: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Response {
    match tokio::task::spawn_blocking(job).await {
        Ok(Ok(mut value)) => {
            value["success"] = json!(true);
            (StatusCode::OK, Json(value)).into_response()
        }
        Ok(Err(error)) => fail(StatusCode::BAD_REQUEST, error),
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

#[derive(Deserialize)]
struct PathQuery {
    path: String,
}

async fn dif_map(
    Extension(state): Extension<SharedSystemConfig>,
    Query(query): Query<PathQuery>,
) -> Response {
    let root = match folder_of(&state).await {
        Ok(root) => root,
        Err(message) => return fail(StatusCode::BAD_REQUEST, message),
    };
    run(move || dif::map_file(&root, &query.path)).await
}

#[derive(Deserialize)]
struct ApplyBody {
    path: String,
    #[serde(flatten)]
    patch: dif::Patch,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    write: bool,
}

async fn dif_apply(
    Extension(state): Extension<SharedSystemConfig>,
    Json(body): Json<ApplyBody>,
) -> Response {
    let root = match folder_of(&state).await {
        Ok(root) => root,
        Err(message) => return fail(StatusCode::BAD_REQUEST, message),
    };
    run(move || dif::apply_file(&root, &body.path, &body.patch, body.dry_run, body.write)).await
}

async fn lego_list() -> Response {
    run(|| Ok(json!({ "stores": lego::list_stores() }))).await
}

async fn lego_map(Path(name): Path<String>) -> Response {
    run(move || lego::Store::open_named(&name, false)?.map()).await
}

async fn lego_block(Path((name, id)): Path<(String, i64)>) -> Response {
    run(move || {
        let block = lego::Store::open_named(&name, false)?.get(id)?;
        Ok(json!({
            "id": block.id,
            "position": block.position,
            "hash": super::units::short_hash(&block.content),
            "content": block.content,
        }))
    })
    .await
}

async fn lego_edit(
    Extension(state): Extension<SharedSystemConfig>,
    Path(name): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let root = match folder_of(&state).await {
        Ok(root) => root,
        Err(message) => return fail(StatusCode::BAD_REQUEST, message),
    };
    let write = body["write"].as_bool().unwrap_or(false);
    run(move || lego::run_action(&root, &name, &body, write)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::fileio::scratch_dir;
    use crate::system::config::SystemConfig;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    #[tokio::test]
    async fn dif_routes_work_over_http() {
        let dir = scratch_dir("routes");
        std::fs::write(dir.join("a.rs"), "fn a() {}\n\nfn b() {}\n").unwrap();

        let system: SharedSystemConfig = Arc::new(RwLock::new(Some(SystemConfig {
            agent_folder: dir.to_string_lossy().into(),
        })));
        let config: SharedConfig = Arc::new(RwLock::new(None));
        let app = routes().layer(Extension(system)).with_state(config);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let client = reqwest::Client::new();

        let map: Value = client
            .get(format!("{base}/api/dif/map?path=a.rs"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(map["success"], true);
        assert_eq!(map["units"].as_array().unwrap().len(), 2);
        let body = |write: bool, dry_run: bool| {
            json!({
                "path": "a.rs",
                "file_hash": map["file_hash"],
                "dry_run": dry_run,
                "write": write,
                "ops": [{"op":"insert_after","at":{"n":1,"hash":map["units"][0]["hash"]},"content":"fn novo() {}\n\n"}]
            })
        };
        let post = |payload: Value| {
            let client = client.clone();
            let url = format!("{base}/api/dif/apply");
            async move { client.post(url).json(&payload).send().await.unwrap() }
        };

        // sem write: recusa (400) e o arquivo fica intacto
        assert_eq!(post(body(false, false)).await.status(), 400);
        assert_eq!(
            std::fs::read_to_string(dir.join("a.rs")).unwrap(),
            "fn a() {}\n\nfn b() {}\n"
        );
        // simulação funciona sem write
        assert_eq!(post(body(false, true)).await.status(), 200);
        // aplicação real
        let done: Value = post(body(true, false)).await.json().await.unwrap();
        assert_eq!(done["written"], true);
        assert!(std::fs::read_to_string(dir.join("a.rs"))
            .unwrap()
            .contains("fn novo()"));
        // patch velho é recusado
        assert_eq!(post(body(true, false)).await.status(), 400);
        // caminho fora da pasta
        let escape: Value = client
            .get(format!("{base}/api/dif/map?path=../etc/passwd"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(escape["success"], false);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn lego_edit_needs_write_and_known_action() {
        let dir = scratch_dir("routes-lego");
        let err = lego::run_action(&dir, "x", &json!({"action":"insert","content":"a"}), false)
            .unwrap_err();
        assert!(err.contains("escrita"));
        let err = lego::run_action(&dir, "x", &json!({"action":"explodir"}), true).unwrap_err();
        assert!(err.contains("desconhecida"));
        let err = lego::run_action(
            &dir,
            "../fora",
            &json!({"action":"insert","content":"a"}),
            true,
        )
        .unwrap_err();
        assert!(err.contains("Nome inválido"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
