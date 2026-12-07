//! Memória histórica externa ao workspace do projeto.
//! Conversas são evidências históricas, não conhecimento confirmado.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
pub struct ConversationArchive {
    pub session_id: String,
    #[serde(default)]
    pub messages: Vec<ConversationMessage>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConversationMessage {
    pub role: String,
    pub content: String,
}

fn documents_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("XDG_DOCUMENTS_DIR") {
        let candidate = PathBuf::from(path);
        if candidate.is_absolute() { return candidate; }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Documentos")
}

fn safe_component(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { out.push(ch); }
        else if ch.is_whitespace() || ch == '.' { out.push('-'); }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "projeto-sem-nome".into() } else { out.chars().take(80).collect() }
}

pub fn project_memory_dir(workspace: &str) -> Result<PathBuf, String> {
    let root = Path::new(workspace).canonicalize().map_err(|e| format!("Workspace inválido: {e}"))?;
    let name = root.file_name().and_then(|v| v.to_str()).unwrap_or("projeto");
    Ok(documents_dir().join("GrifoAgente").join(safe_component(name)))
}

fn protect_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("Não foi possível criar {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("Não foi possível proteger {}: {e}", path.display()))?;
    }
    Ok(())
}

pub fn initialize() -> Result<(), String> {
    // A raiz é criada por projeto quando o workspace é conhecido.
    Ok(())
}

pub fn archive_conversation(workspace: &str, archive: ConversationArchive) -> Result<Value, String> {
    if archive.session_id.is_empty() || archive.session_id.len() > 80
        || !archive.session_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("Identificador de sessão inválido.".into());
    }
    if archive.messages.len() > 60 { return Err("O arquivo aceita até 60 mensagens por sessão.".into()); }
    let mut messages = Vec::new();
    let mut total = 0usize;
    for message in archive.messages {
        if !matches!(message.role.as_str(), "user" | "assistant") { continue; }
        let content: String = message.content.chars().take(20_000).collect();
        total = total.saturating_add(content.len());
        if total > 500_000 { return Err("Histórico excede o limite de 500 KB.".into()); }
        messages.push(ConversationMessage { role: message.role, content });
    }
    let root = project_memory_dir(workspace)?;
    let conversations = root.join("Historico").join("Conversas");
    let snapshots = root.join("Historico").join("Sessoes_IA");
    let decisions = root.join("Historico").join("Decisoes_Antigas");
    let completed = root.join("Historico").join("Tarefas_Concluidas");
    let confirmed = root.join("Memoria").join("Conhecimento_Confirmado");
    let hypotheses = root.join("Memoria").join("Hipoteses");
    let current = root.join("Memoria").join("Decisoes_Atuais");
    let pending = root.join("Memoria").join("Pendencias");
    let sent = root.join("Contextos").join("Contextos_Enviados");
    let expanded = root.join("Contextos").join("Contextos_Recuperados");
    let indices = root.join("Indices");
    for dir in [&conversations,&snapshots,&decisions,&completed,&confirmed,&hypotheses,&current,&pending,&sent,&expanded,&indices] {
        protect_dir(dir)?;
    }
    let payload = json!({
        "session_id": archive.session_id,
        "project": Path::new(workspace).file_name().and_then(|v| v.to_str()).unwrap_or("projeto"),
        "classification": "historical_unverified",
        "updated_at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_secs()).unwrap_or(0).to_string(),
        "messages": messages,
        "notice": "Registro histórico. Não trate declarações como fatos confirmados sem evidências independentes."
    });
    let destination = conversations.join(format!("{}.json", archive.session_id));
    let temporary = conversations.join(format!("{}.json.tmp", archive.session_id));
    let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&temporary, &destination).map_err(|e| e.to_string())?;
    Ok(json!({"success":true,"archived":true,"path":destination,"message_count":payload["messages"].as_array().map_or(0, |v|v.len()),"classification":"historical_unverified"}))
}
