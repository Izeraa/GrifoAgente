//! Catálogo de modelos para endpoints compatíveis com a API OpenAI.
//! A descoberta registra apenas IDs retornados pelo servidor; capacidades e preço
//! permanecem desconhecidos até haver evidência explícita.

use axum::{
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::HashMap, time::Duration};

#[derive(Serialize)]
struct CatalogModel {
    provider_id: i64,
    model_id: String,
    display_name: String,
    access_tier: String,
    streaming: Option<bool>,
    tool_calling: Option<bool>,
    vision: Option<bool>,
    structured_json: Option<bool>,
    context_window: Option<u32>,
    discovered_at: String,
}

fn db() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::storage::paths::data_file("grifo.sqlite3"))?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS provider_models (
            provider_id INTEGER NOT NULL,
            model_id TEXT NOT NULL,
            display_name TEXT NOT NULL,
            access_tier TEXT NOT NULL DEFAULT 'unknown'
                CHECK(access_tier IN ('free','paid','unknown')),
            streaming INTEGER,
            tool_calling INTEGER,
            vision INTEGER,
            structured_json INTEGER,
            context_window INTEGER,
            discovered_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY(provider_id, model_id)
        );
        CREATE INDEX IF NOT EXISTS idx_provider_models_provider ON provider_models(provider_id);",
    )?;
    Ok(conn)
}

async fn connection(id: i64) -> Result<(String, String, String), String> {
    let conn = db().map_err(|_| "Não foi possível abrir o catálogo SQLite.".to_string())?;
    let (provider, base_url, secret_ref): (String, String, String) = conn.query_row(
        "SELECT provider, base_url, secret_ref FROM provider_connections WHERE id=?1 AND enabled=1",
        [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    ).map_err(|error| match error {
        rusqlite::Error::QueryReturnedNoRows => "Conexão não encontrada ou desabilitada.".to_string(),
        _ => "Não foi possível consultar a conexão no SQLite.".to_string(),
    })?;
    let secrets: HashMap<String, String> =
        match tokio::fs::read_to_string(crate::storage::paths::data_file("grifo-secrets.json"))
            .await
        {
            Ok(data) => serde_json::from_str(&data)
                .map_err(|_| "Arquivo de credenciais inválido.".to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
            Err(_) => return Err("Não foi possível ler as credenciais.".into()),
        };
    let key = secrets.get(&secret_ref).cloned().unwrap_or_default();
    Ok((provider, base_url, key))
}

async fn discover(Path(id): Path<i64>) -> Response {
    let (provider, base_url, key) = match connection(id).await {
        Ok(value) => value,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"success":false,"error":e})),
            )
                .into_response()
        }
    };
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
    {
        Ok(c) => c,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"success":false,"error":"Não foi possível criar cliente HTTP."})),
            )
                .into_response()
        }
    };
    let mut request = client.get(format!("{}/models", base_url.trim_end_matches('/')));
    if !key.is_empty() {
        if provider == "anthropic" {
            request = request
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01");
        } else {
            request = request.bearer_auth(key);
        }
    }
    let response = match request.send().await {
        Ok(r) => r,
        Err(e) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({"success":false,"error":format!("Falha de conexão: {e}")})),
            )
                .into_response()
        }
    };
    let status = response.status();
    if !status.is_success() {
        return (StatusCode::BAD_GATEWAY, Json(json!({"success":false,"http_status":status.as_u16(),"error":"O provedor recusou a consulta de modelos. Verifique endpoint, chave e permissões."}))).into_response();
    }
    let payload: Value = match response.json().await {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({"success":false,"error":"Resposta /models não é JSON válido."})),
            )
                .into_response()
        }
    };
    let Some(items) = payload.get("data").and_then(Value::as_array) else {
        return (StatusCode::BAD_GATEWAY, Json(json!({"success":false,"error":"Resposta incompatível: esperado objeto com data[]."}))).into_response();
    };
    let models: Vec<(String, String)> = items
        .iter()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.trim();
            if id.is_empty() || id.len() > 300 {
                return None;
            }
            let name = item.get("name").and_then(Value::as_str).unwrap_or(id);
            Some((id.to_string(), name.chars().take(300).collect()))
        })
        .collect();
    let conn = match db() {
        Ok(c) => c,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"success":false,"error":"Não foi possível persistir o catálogo."})),
            )
                .into_response()
        }
    };
    let tx = match conn.unchecked_transaction() {
        Ok(t) => t,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"success":false,"error":"Não foi possível iniciar atualização do catálogo."}))).into_response(),
    };
    if tx
        .execute("DELETE FROM provider_models WHERE provider_id=?1", [id])
        .is_err()
    {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"success":false,"error":"Falha ao substituir o catálogo anterior."})),
        )
            .into_response();
    }
    for (model_id, display_name) in &models {
        if tx
            .execute(
                "INSERT INTO provider_models(provider_id,model_id,display_name)
            VALUES (?1,?2,?3) ON CONFLICT(provider_id,model_id) DO UPDATE SET
            display_name=excluded.display_name, discovered_at=datetime('now')",
                params![id, model_id, display_name],
            )
            .is_err()
        {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"success":false,"error":"Falha ao salvar modelos."})),
            )
                .into_response();
        }
    }
    if tx.commit().is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"success":false,"error":"Falha ao concluir catálogo."})),
        )
            .into_response();
    }
    (StatusCode::OK, Json(json!({"success":true,"provider_id":id,"connection_test":"ok","discovered":models.len(),
        "models":models.iter().map(|(model_id,name)| json!({"id":model_id,"name":name,"access_tier":"unknown",
        "capabilities":{"streaming":null,"tool_calling":null,"vision":null,"structured_json":null,"context_window":null}})).collect::<Vec<_>>(),
        "note":"A API confirmou que o modelo está listado. Preço e capacidades permanecem desconhecidos; configure-os somente com fonte verificável."
    }))).into_response()
}

async fn list(Path(id): Path<i64>) -> Response {
    let conn = match db() {
        Ok(c) => c,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"success":false,"error":"Falha ao abrir catálogo."})),
            )
                .into_response()
        }
    };
    let mut stmt = match conn.prepare("SELECT provider_id,model_id,display_name,access_tier,streaming,tool_calling,vision,structured_json,context_window,discovered_at FROM provider_models WHERE provider_id=?1 ORDER BY model_id") {
        Ok(s) => s, Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"success":false,"error":"Falha ao consultar catálogo."}))).into_response()
    };
    let rows = stmt.query_map([id], |r| {
        Ok(CatalogModel {
            provider_id: r.get(0)?,
            model_id: r.get(1)?,
            display_name: r.get(2)?,
            access_tier: r.get(3)?,
            streaming: r.get(4)?,
            tool_calling: r.get(5)?,
            vision: r.get(6)?,
            structured_json: r.get(7)?,
            context_window: r.get(8)?,
            discovered_at: r.get(9)?,
        })
    });
    let models = match rows.and_then(|r| r.collect::<rusqlite::Result<Vec<_>>>()) {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"success":false,"error":"Falha ao ler modelos."})),
            )
                .into_response()
        }
    };
    (
        StatusCode::OK,
        Json(json!({"success":true,"models":models})),
    )
        .into_response()
}

pub fn routes() -> Router<crate::intelligence::config::SharedConfig> {
    Router::<crate::intelligence::config::SharedConfig>::new()
        .route("/api/providers/{id}/discover", post(discover))
        .route("/api/providers/{id}/models", get(list))
}
