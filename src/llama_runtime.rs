//! Gerencia o llama-server (llama.cpp) como runtime local opcional do Grifo Sentinela.
use std::{path::PathBuf, process::Stdio, sync::OnceLock, time::Duration};
use tokio::{process::{Child, Command}, sync::Mutex};

static SERVER: OnceLock<Mutex<Option<Child>>> = OnceLock::new();
fn server() -> &'static Mutex<Option<Child>> { SERVER.get_or_init(|| Mutex::new(None)) }

fn model_file() -> Result<PathBuf, String> {
    let mut dir = PathBuf::from("guf");
    if !dir.is_dir() { dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/guf")); }
    let entries = std::fs::read_dir(&dir).map_err(|_| format!("Pasta {} não encontrada. Crie a pasta guf na raiz do projeto e coloque nela um modelo .gguf.", dir.display()))?;
    let mut models = entries.filter_map(Result::ok).map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf"))).collect::<Vec<_>>();
    models.sort();
    models.into_iter().next().ok_or_else(|| format!("Nenhum arquivo .gguf encontrado em {}.", dir.display()))
}

async fn healthy() -> bool {
    reqwest::Client::new().get("http://127.0.0.1:8080/health")
        .timeout(Duration::from_secs(2)).send().await.is_ok_and(|r| r.status().is_success())
}

pub async fn status() -> serde_json::Value {
    let model = model_file().ok();
    let mut guard = server().lock().await;
    let owned = if let Some(child) = guard.as_mut() {
        match child.try_wait() { Ok(Some(_)) => { *guard = None; false }, Ok(None) => true, Err(_) => false }
    } else { false };
    serde_json::json!({
        "success": true, "enabled": crate::sentinel::load_settings().map(|s| s.enabled).unwrap_or(false),
        "runtime": if healthy().await { "online" } else { "offline" },
        "managed_by_grifo": owned, "model_found": model.is_some(),
        "model_file": model.and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())),
        "model_directory": "guf", "runtime_command": "llama-server"
    })
}

pub async fn start() -> Result<serde_json::Value, String> {
    if healthy().await {
        let mut settings = crate::sentinel::load_settings().map_err(|e| e.to_string())?;
        settings.enabled = true;
        crate::sentinel::save_settings(&settings)?;
        return Ok(status().await);
    }
    let model = model_file()?;
    let mut guard = server().lock().await;
    if let Some(child) = guard.as_mut() {
        if child.try_wait().map_err(|e| e.to_string())?.is_none() {
            drop(guard);
            return Err("O llama-server foi iniciado, mas ainda não respondeu. Aguarde e tente novamente.".into());
        }
        *guard = None;
    }
    let child = Command::new("llama-server")
        .arg("-m").arg(&model).arg("--host").arg("127.0.0.1")
        .arg("--port").arg("8080").arg("--ctx-size").arg("2048")
        .arg("--alias").arg(model.file_stem().unwrap_or_default().to_string_lossy().as_ref())
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .kill_on_drop(true).spawn()
        .map_err(|e| format!("Não foi possível iniciar llama-server. Instale o runtime llama.cpp e deixe llama-server no PATH. Detalhe: {e}"))?;
    *guard = Some(child);
    drop(guard);
    for _ in 0..40 {
        if healthy().await {
            let mut settings = crate::sentinel::load_settings().map_err(|e| e.to_string())?;
            settings.enabled = true;
            settings.base_url = "http://127.0.0.1:8080/v1".into();
            settings.model = model.file_stem().unwrap_or_default().to_string_lossy().to_string();
            crate::sentinel::save_settings(&settings)?;
            return Ok(status().await);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        let mut guard = server().lock().await;
        if let Some(child) = guard.as_mut() {
            if child.try_wait().map_err(|e| e.to_string())?.is_some() {
                *guard = None;
                return Err("llama-server encerrou antes de ficar pronto. Confira a instalação do llama.cpp e o arquivo GGUF.".into());
            }
        }
    }
    let mut guard = server().lock().await;
    if let Some(mut child) = guard.take() { let _ = child.kill().await; let _ = child.wait().await; }
    Err("Tempo esgotado aguardando o llama-server. O modelo pode ser grande para a memória disponível.".into())
}

pub async fn stop() -> Result<serde_json::Value, String> {
    let mut guard = server().lock().await;
    if let Some(mut child) = guard.take() { let _ = child.kill().await; let _ = child.wait().await; }
    drop(guard);
    let mut settings = crate::sentinel::load_settings().map_err(|e| e.to_string())?;
    settings.enabled = false;
    crate::sentinel::save_settings(&settings)?;
    Ok(status().await)
}
