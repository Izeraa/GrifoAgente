//! Runtime local da Sentinela: prioriza llamafile empacotado e aceita llama-server como fallback.
use std::{path::PathBuf, process::Stdio, sync::OnceLock, time::Duration};
use tokio::{
    process::{Child, Command},
    sync::Mutex,
};

static SERVER: OnceLock<Mutex<Option<Child>>> = OnceLock::new();
const DEFAULT_PORT: u16 = 8081;

fn server() -> &'static Mutex<Option<Child>> {
    SERVER.get_or_init(|| Mutex::new(None))
}

#[derive(Clone, Copy)]
enum RuntimeKind {
    Llamafile,
    LlamaServer,
}

struct RuntimeCandidate {
    kind: RuntimeKind,
    path: PathBuf,
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn first_model_in(dirs: &[PathBuf], extension: &str) -> Option<PathBuf> {
    let mut files = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(extension))
            {
                files.push(path);
            }
        }
    }
    files.sort_by_key(|path| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        (!name.contains("qwen2.5-0.5b"), name)
    });
    files.into_iter().next()
}

fn runtime_candidate() -> Option<RuntimeCandidate> {
    if let Some(explicit) = std::env::var_os("GRIFO_SENTINEL_LLAMAFILE") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(RuntimeCandidate {
                kind: RuntimeKind::Llamafile,
                path,
            });
        }
    }
    let mut llamafile_dirs = vec![PathBuf::from("guf")];
    if let Some(home) = home_dir() {
        llamafile_dirs.push(home.join("Aplicativos/llamafile/models"));
        llamafile_dirs.push(home.join("Aplicativos/llamafile"));
    }
    if let Some(path) = first_model_in(&llamafile_dirs, "llamafile") {
        return Some(RuntimeCandidate {
            kind: RuntimeKind::Llamafile,
            path,
        });
    }
    let gguf_dirs = vec![PathBuf::from("guf")];
    first_model_in(&gguf_dirs, "gguf").map(|path| RuntimeCandidate {
        kind: RuntimeKind::LlamaServer,
        path,
    })
}

fn configured_endpoint() -> (String, String, u16) {
    let settings = crate::sentinel::load_settings().ok();
    let raw = settings
        .as_ref()
        .map(|s| s.base_url.as_str())
        .unwrap_or("http://127.0.0.1:8081/v1");
    let parsed = reqwest::Url::parse(raw).ok();
    let scheme = parsed
        .as_ref()
        .map(|u| u.scheme())
        .unwrap_or("http")
        .to_string();
    let host = parsed
        .as_ref()
        .and_then(|u| u.host_str())
        .unwrap_or("127.0.0.1")
        .to_string();
    let port = parsed
        .as_ref()
        .and_then(|u| u.port_or_known_default())
        .unwrap_or(DEFAULT_PORT);
    (scheme, host, port)
}

async fn healthy() -> bool {
    let (scheme, host, port) = configured_endpoint();
    let authority_host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    let url = format!("{scheme}://{authority_host}:{port}/health");
    reqwest::Client::new()
        .get(url)
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}

fn runtime_name(kind: RuntimeKind) -> &'static str {
    match kind {
        RuntimeKind::Llamafile => "llamafile",
        RuntimeKind::LlamaServer => "llama-server",
    }
}

pub async fn status() -> serde_json::Value {
    let candidate = runtime_candidate();
    let mut guard = server().lock().await;
    let owned = if let Some(child) = guard.as_mut() {
        match child.try_wait() {
            Ok(Some(_)) => {
                *guard = None;
                false
            }
            Ok(None) => true,
            Err(_) => false,
        }
    } else {
        false
    };
    let (_, host, port) = configured_endpoint();
    serde_json::json!({
        "success": true,
        "enabled": crate::sentinel::load_settings().map(|s| s.enabled).unwrap_or(false),
        "runtime": if healthy().await { "online" } else { "offline" },
        "managed_by_grifo": owned,
        "model_found": candidate.is_some(),
        "model_file": candidate.as_ref().and_then(|c| c.path.file_name().map(|n| n.to_string_lossy().to_string())),
        "model_path": candidate.as_ref().map(|c| c.path.to_string_lossy().to_string()),
        "model_directory": "guf ou ~/Aplicativos/llamafile/models",
        "runtime_command": candidate.as_ref().map(|c| runtime_name(c.kind)).unwrap_or("não encontrado"),
        "host": host,
        "port": port
    })
}

pub async fn start() -> Result<serde_json::Value, String> {
    if healthy().await {
        let mut settings = crate::sentinel::load_settings().map_err(|e| e.to_string())?;
        settings.enabled = true;
        crate::sentinel::save_settings(&settings)?;
        return Ok(status().await);
    }
    let candidate = runtime_candidate().ok_or_else(|| {
        "Nenhum runtime/modelo da Sentinela foi encontrado. Coloque um .llamafile em ~/Aplicativos/llamafile/models ou um .gguf em guf (com llama-server instalado), ou defina GRIFO_SENTINEL_LLAMAFILE.".to_string()
    })?;
    let (scheme, host, port) = configured_endpoint();
    if !matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1") {
        return Err("A Sentinela só pode iniciar em endereço local (loopback).".into());
    }
    if scheme != "http" {
        return Err(
            "O runtime local da Sentinela usa HTTP; configure http://127.0.0.1:PORTA/v1.".into(),
        );
    }

    let mut guard = server().lock().await;
    if let Some(child) = guard.as_mut() {
        if child.try_wait().map_err(|e| e.to_string())?.is_none() {
            drop(guard);
            return Err("O runtime da Sentinela foi iniciado, mas ainda não respondeu. Aguarde e tente novamente.".into());
        }
        *guard = None;
    }

    let model_name = candidate
        .path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let mut command = match candidate.kind {
        RuntimeKind::Llamafile => {
            // Os arquivos gerados pelo gerenciador usam três pontos em .args para repassar
            // --server, --host e --port ao runtime. APE deve ser iniciado via sh.
            let mut cmd = Command::new("sh");
            cmd.arg(&candidate.path)
                .arg("--server")
                .arg("--host")
                .arg(&host)
                .arg("--port")
                .arg(port.to_string());
            cmd
        }
        RuntimeKind::LlamaServer => {
            let mut cmd = Command::new("llama-server");
            cmd.arg("-m")
                .arg(&candidate.path)
                .arg("--host")
                .arg(&host)
                .arg("--port")
                .arg(port.to_string())
                .arg("--ctx-size")
                .arg("2048")
                .arg("--alias")
                .arg(&model_name);
            cmd
        }
    };

    let child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .kill_on_drop(true).spawn()
        .map_err(|e| format!("Não foi possível iniciar {}. Verifique o runtime e o arquivo do modelo. Detalhe: {e}", runtime_name(candidate.kind)))?;
    *guard = Some(child);
    drop(guard);

    for _ in 0..60 {
        if healthy().await {
            let mut settings = crate::sentinel::load_settings().map_err(|e| e.to_string())?;
            settings.enabled = true;
            settings.model = model_name;
            crate::sentinel::save_settings(&settings)?;
            return Ok(status().await);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        let mut guard = server().lock().await;
        if let Some(child) = guard.as_mut() {
            if child.try_wait().map_err(|e| e.to_string())?.is_some() {
                *guard = None;
                return Err(format!("{} encerrou antes de ficar pronto. Confira o modelo, os argumentos e a memória disponível.", runtime_name(candidate.kind)));
            }
        }
    }
    let mut guard = server().lock().await;
    if let Some(mut child) = guard.take() {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    Err("Tempo esgotado aguardando o runtime da Sentinela. O modelo pode ser grande para a memória disponível ou a porta pode estar ocupada.".into())
}

pub async fn stop() -> Result<serde_json::Value, String> {
    let mut guard = server().lock().await;
    if let Some(mut child) = guard.take() {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    drop(guard);
    let mut settings = crate::sentinel::load_settings().map_err(|e| e.to_string())?;
    settings.enabled = false;
    crate::sentinel::save_settings(&settings)?;
    Ok(status().await)
}
