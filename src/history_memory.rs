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
        if candidate.is_absolute() {
            return candidate;
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Documentos")
}

fn safe_component(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() || ch == '.' {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "projeto-sem-nome".into()
    } else {
        out.chars().take(80).collect()
    }
}

pub fn project_memory_dir(workspace: &str) -> Result<PathBuf, String> {
    let root = Path::new(workspace)
        .canonicalize()
        .map_err(|e| format!("Workspace inválido: {e}"))?;
    let name = root
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("projeto");
    Ok(documents_dir()
        .join("GrifoAgente")
        .join(safe_component(name)))
}

fn prepare_project_root(workspace: &str) -> Result<PathBuf, String> {
    let memory_base = documents_dir().join("GrifoAgente");
    protect_dir(&memory_base)?;
    let project_root = project_memory_dir(workspace)?;
    protect_dir(&project_root)?;
    Ok(project_root)
}

fn protect_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|e| format!("Não foi possível criar {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("Não foi possível proteger {}: {e}", path.display()))?;
    }
    Ok(())
}

pub fn search_conversations(workspace: &str, terms: &[String]) -> Value {
    let root = match project_memory_dir(workspace) {
        Ok(path) => path.join("Historico").join("Conversas"),
        Err(error) => return json!({"available":false,"reason":error,"selected":[],"omitted":0}),
    };
    let entries = match std::fs::read_dir(&root) {
        Ok(value) => value,
        Err(_) => {
            return json!({"available":true,"selected":[],"omitted":0,"note":"Ainda não há conversas arquivadas."})
        }
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|v| v.to_str()) != Some("json") {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, path))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let total = files.len();
    let mut candidates = Vec::new();
    for (_, path) in files.into_iter().take(80) {
        let raw = match std::fs::read_to_string(&path) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let value: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let messages = value["messages"].as_array().cloned().unwrap_or_default();
        let transcript = messages
            .iter()
            .filter_map(|m| {
                let role = m["role"].as_str()?;
                let content = m["content"].as_str()?;
                Some(format!("{role}: {content}"))
            })
            .collect::<Vec<_>>()
            .join("\n");
        let haystack =
            format!("{} {}", value["project"].as_str().unwrap_or(""), transcript).to_lowercase();
        let score = terms
            .iter()
            .filter(|term| haystack.contains(term.as_str()))
            .count();
        if score > 0 {
            candidates.push((
                score,
                value["session_id"].as_str().unwrap_or("sessao").to_string(),
                transcript,
            ));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    let omitted = total.saturating_sub(candidates.len().min(3));
    let mut remaining = 5000usize;
    let selected: Vec<Value> = candidates
        .into_iter()
        .take(3)
        .filter_map(|(score, session, transcript)| {
            if remaining == 0 {
                return None;
            }
            let excerpt: String = transcript.chars().take(remaining.min(1600)).collect();
            remaining = remaining.saturating_sub(excerpt.len());
            Some(json!({"session_id":session,"keyword_matches":score,"excerpt":excerpt}))
        })
        .collect();
    json!({
        "available":true,
        "classification":"historical_unverified",
        "selected":selected,
        "omitted":omitted,
        "searched_sessions":total,
        "selection_method":"lexical_keyword_match",
        "warning":"Histórico registra o que foi dito, não comprova que as afirmações sejam verdadeiras. Verifique decisões e fatos no projeto atual."
    })
}

pub fn record_context_audit(
    workspace: &str,
    task_id: i64,
    goal: &str,
    context: &Value,
) -> Result<Value, String> {
    let root = prepare_project_root(workspace)?
        .join("Contextos")
        .join("Contextos_Enviados");
    protect_dir(&root)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|v| v.as_nanos())
        .unwrap_or(0);
    let selected = context["selected"].as_array().cloned().unwrap_or_default();
    let audit = json!({
        "task_id":task_id,
        "goal":goal,
        "created_at_unix":now,
        "selected_sessions":selected.iter().map(|v|v["session_id"].clone()).collect::<Vec<_>>(),
        "selected_count":selected.len(),
        "omitted_sessions":context["omitted"],
        "searched_sessions":context["searched_sessions"],
        "selection_method":context["selection_method"],
        "warning":context["warning"]
    });
    let path = root.join(format!("task-{task_id}-{now}.json"));
    let bytes = serde_json::to_vec_pretty(&audit).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    Ok(json!({"path":path,"audit":audit}))
}

pub fn archive_conversation(
    workspace: &str,
    archive: ConversationArchive,
) -> Result<Value, String> {
    if archive.session_id.is_empty()
        || archive.session_id.len() > 80
        || !archive
            .session_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Identificador de sessão inválido.".into());
    }
    if archive.messages.len() > 60 {
        return Err("O arquivo aceita até 60 mensagens por sessão.".into());
    }
    let mut messages = Vec::new();
    let mut total = 0usize;
    for message in archive.messages {
        if !matches!(message.role.as_str(), "user" | "assistant") {
            continue;
        }
        let content: String = message.content.chars().take(20_000).collect();
        total = total.saturating_add(content.len());
        if total > 500_000 {
            return Err("Histórico excede o limite de 500 KB.".into());
        }
        messages.push(ConversationMessage {
            role: message.role,
            content,
        });
    }
    let root = prepare_project_root(workspace)?;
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
    let directories = vec![
        root.clone(),
        root.join("Historico"),
        root.join("Memoria"),
        root.join("Contextos"),
        conversations.clone(),
        snapshots,
        decisions,
        completed,
        confirmed,
        hypotheses,
        current,
        pending,
        sent,
        expanded,
        indices,
    ];
    for dir in &directories {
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
        std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&temporary, &destination).map_err(|e| e.to_string())?;
    Ok(
        json!({"success":true,"archived":true,"path":destination,"message_count":payload["messages"].as_array().map_or(0, |v|v.len()),"classification":"historical_unverified"}),
    )
}
