//! Tarefas de trabalho do usuário e pacotes compactos para modelos externos.
//! Diferente de tasks.sqlite3, que guarda jobs internos do scheduler.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

fn db() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::storage::paths::data_file("grifo.sqlite3"))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(conn)
}

pub fn initialize() -> rusqlite::Result<()> {
    let conn = db()?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS work_tasks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            goal TEXT NOT NULL,
            mode TEXT NOT NULL CHECK(mode IN ('guided','free')),
            scope_json TEXT NOT NULL DEFAULT '[]',
            non_goals_json TEXT NOT NULL DEFAULT '[]',
            acceptance_json TEXT NOT NULL DEFAULT '[]',
            checks_json TEXT NOT NULL DEFAULT '[]',
            status TEXT NOT NULL DEFAULT 'prepared',
            created_at TEXT NOT NULL DEFAULT(datetime('now')),
            updated_at TEXT NOT NULL DEFAULT(datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_work_tasks_status_id ON work_tasks(status,id);
        CREATE TABLE IF NOT EXISTS work_task_status_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_id INTEGER NOT NULL,
            from_status TEXT NOT NULL,
            to_status TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            source TEXT NOT NULL DEFAULT 'user',
            created_at TEXT NOT NULL DEFAULT(datetime('now')),
            FOREIGN KEY(task_id) REFERENCES work_tasks(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_work_task_status_history_task ON work_task_status_history(task_id,id);
        UPDATE work_tasks SET status='prepared' WHERE status='queued';
        CREATE TABLE IF NOT EXISTS work_task_handoffs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_id INTEGER NOT NULL,
            version INTEGER NOT NULL,
            snapshot_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT(datetime('now')),
            UNIQUE(task_id,version),
            FOREIGN KEY(task_id) REFERENCES work_tasks(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_work_task_handoffs_task ON work_task_handoffs(task_id,version);"
    )?; 
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWorkTask {
    pub goal: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default)]
    pub non_goals: Vec<String>,
    #[serde(default)]
    pub acceptance_criteria: Vec<String>,
    #[serde(default)]
    pub required_checks: Vec<String>,
}

fn default_mode() -> String { "guided".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkTask {
    pub id: i64,
    pub goal: String,
    pub mode: String,
    pub scope: Vec<String>,
    pub non_goals: Vec<String>,
    pub acceptance_criteria: Vec<String>,
    pub required_checks: Vec<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

fn clean_list(items: &[String], field: &str) -> Result<Vec<String>, String> {
    if items.len() > 64 {
        return Err(format!("A lista '{field}' aceita no máximo 64 itens."));
    }
    let mut clean = Vec::new();
    for item in items {
        let value = item.trim();
        if value.is_empty() { continue; }
        if value.len() > 500 {
            return Err(format!("Um item de '{field}' ultrapassa 500 caracteres."));
        }
        clean.push(value.to_string());
    }
    Ok(clean)
}

fn encode(items: &[String]) -> rusqlite::Result<String> {
    serde_json::to_string(items)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

fn decode(value: String) -> Vec<String> {
    serde_json::from_str(&value).unwrap_or_default()
}

pub fn create(input: CreateWorkTask) -> Result<WorkTask, String> {
    let goal = input.goal.trim();
    if goal.is_empty() || goal.len() > 5000 {
        return Err("O objetivo precisa ter entre 1 e 5.000 caracteres.".into());
    }
    let mode = input.mode.trim().to_ascii_lowercase();
    if !matches!(mode.as_str(), "guided" | "free") {
        return Err("Modo inválido: use guided ou free.".into());
    }
    let scope = clean_list(&input.scope, "scope")?;
    let non_goals = clean_list(&input.non_goals, "non_goals")?;
    let acceptance = clean_list(&input.acceptance_criteria, "acceptance_criteria")?;
    let checks = clean_list(&input.required_checks, "required_checks")?;
    let scope_json = encode(&scope).map_err(|e| e.to_string())?;
    let non_goals_json = encode(&non_goals).map_err(|e| e.to_string())?;
    let acceptance_json = encode(&acceptance).map_err(|e| e.to_string())?;
    let checks_json = encode(&checks).map_err(|e| e.to_string())?;
    let conn = db().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO work_tasks(goal,mode,scope_json,non_goals_json,acceptance_json,checks_json)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![goal, mode, scope_json, non_goals_json, acceptance_json, checks_json],
    ).map_err(|e| e.to_string())?;
    get(conn.last_insert_rowid()).map_err(|e| e.to_string())?
        .ok_or_else(|| "A tarefa foi salva, mas não pôde ser recuperada.".to_string())
}

fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkTask> {
    Ok(WorkTask {
        id: row.get(0)?,
        goal: row.get(1)?,
        mode: row.get(2)?,
        scope: decode(row.get(3)?),
        non_goals: decode(row.get(4)?),
        acceptance_criteria: decode(row.get(5)?),
        required_checks: decode(row.get(6)?),
        status: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

const SELECT_TASK: &str = "SELECT id,goal,mode,scope_json,non_goals_json,acceptance_json,checks_json,status,created_at,updated_at FROM work_tasks";

pub fn get(id: i64) -> rusqlite::Result<Option<WorkTask>> {
    db()?.query_row(&format!("{SELECT_TASK} WHERE id=?1"), [id], from_row).optional()
}

pub fn list() -> rusqlite::Result<Vec<WorkTask>> {
    let conn = db()?;
    let mut stmt = conn.prepare(&format!("{SELECT_TASK} ORDER BY id DESC LIMIT 50"))?;
    let rows = stmt.query_map([], from_row)?;
    rows.collect()
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateWorkTaskStatus {
    pub status: String,
    #[serde(default)]
    pub note: String,
}

pub fn status_transition_allowed(from: &str, to: &str) -> bool {
    match from {
        "prepared" => matches!(to, "running" | "cancelled" | "needs_user"),
        "running" => matches!(to, "partial" | "blocked" | "completed" | "failed" | "cancelled" | "needs_user"),
        "partial" => matches!(to, "running" | "blocked" | "completed" | "cancelled" | "needs_user"),
        "blocked" => matches!(to, "running" | "cancelled" | "needs_user"),
        "needs_user" => matches!(to, "running" | "cancelled"),
        "failed" => matches!(to, "running" | "cancelled"),
        "completed" | "cancelled" => false,
        _ => false,
    }
}

pub fn set_status(id: i64, status: &str, note: &str) -> Result<WorkTask, String> {
    set_status_with_source(id, status, note, "user")
}

pub fn set_status_with_source(id: i64, status: &str, note: &str, source: &str) -> Result<WorkTask, String> {
    const VALID: &[&str] = &["prepared", "running", "partial", "blocked", "completed", "failed", "cancelled", "needs_user"];
    if !matches!(source, "user" | "sentinel") { return Err("Origem de transição inválida.".into()); }
    let next = status.trim().to_ascii_lowercase();
    if !VALID.contains(&next.as_str()) { return Err("Estado inválido.".into()); }
    let note = note.trim();
    if note.len() > 2000 { return Err("A observação aceita no máximo 2.000 caracteres.".into()); }
    let mut conn = db().map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let current: Option<String> = tx.query_row("SELECT status FROM work_tasks WHERE id=?1", [id], |row| row.get(0)).optional().map_err(|e| e.to_string())?;
    let current = current.ok_or_else(|| "Tarefa não encontrada.".to_string())?;
    if !status_transition_allowed(&current, &next) { return Err(format!("Transição de '{}' para '{}' não permitida.", current, next)); }
    tx.execute("UPDATE work_tasks SET status=?1, updated_at=datetime('now') WHERE id=?2", params![next, id]).map_err(|e| e.to_string())?;
    tx.execute("INSERT INTO work_task_status_history(task_id,from_status,to_status,note,source) VALUES(?1,?2,?3,?4,?5)", params![id, current, next, note, source]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    get(id).map_err(|e| e.to_string())?.ok_or_else(|| "Tarefa atualizada, mas não pôde ser recuperada.".into())
}
pub fn status_history(id: i64) -> rusqlite::Result<Vec<Value>> {
    let conn = db()?;
    let mut stmt = conn.prepare(
        "SELECT from_status,to_status,note,source,created_at FROM work_task_status_history WHERE task_id=?1 ORDER BY id"
    )?;
    let rows = stmt.query_map([id], |row| Ok(json!({
        "from": row.get::<_, String>(0)?,
        "to": row.get::<_, String>(1)?,
        "note": row.get::<_, String>(2)?,
        "source": row.get::<_, String>(3)?,
        "created_at": row.get::<_, String>(4)?
    })))?;
    rows.collect()
}

fn render_packet(task: &WorkTask) -> String {
    let bullets = |items: &[String], empty: &str| {
        if items.is_empty() { format!("- {empty}\n") }
        else { items.iter().map(|item| format!("- {item}\n")).collect::<String>() }
    };
    let mode_instruction = if task.mode == "free" {
        "Você tem liberdade para escolher a estratégia e a ordem das ferramentas. Preserve o objetivo e o escopo."
    } else {
        "Siga o objetivo e o escopo. Use somente o contexto necessário e evite trabalho fora do pedido."
    };
    format!(
        "# Tarefa Grifo #{}\n\n## Objetivo\n{}\n\n## Modo\n{}\n\n## Escopo da tarefa\n{}\nO escopo descrito aqui não amplia permissões: o acesso real continua limitado à pasta e às ferramentas autorizadas no Grifo.\n\n## Não solicitado\n{}\n## Critérios de conclusão\n{}\n## Verificações necessárias\n{}\n## Instruções\n{}\n\nExecute o trabalho usando as ferramentas disponíveis do Grifo. Não declare sucesso sem evidências. Se faltar uma informação essencial ou houver conflito com a intenção do usuário, pare a parte afetada e peça esclarecimento.\n",
        task.id,
        task.goal,
        task.mode,
        bullets(&task.scope, "Não especificado; use somente a pasta e as ferramentas autorizadas no Grifo."),
        bullets(&task.non_goals, "Não foram definidos não-objetivos adicionais; não amplie o pedido por iniciativa própria."),
        bullets(&task.acceptance_criteria, "Relate o que foi feito e quais evidências foram obtidas."),
        bullets(&task.required_checks, "Executar apenas verificações pertinentes e necessárias para sustentar a conclusão."),
        mode_instruction
    )
}

pub fn context_packet(id: i64) -> Result<Value, String> {
    let task = get(id).map_err(|e| e.to_string())?
        .ok_or_else(|| "Tarefa não encontrada.".to_string())?;
    let history = status_history(id).map_err(|e| e.to_string())?;
    let continuity = crate::sentinel::task_continuity(id).map_err(|e| e.to_string())?;
    let mut content = render_packet(&task);
    let artifacts = continuity["artifacts"].as_array().cloned().unwrap_or_default();
    let missions = continuity["missions"].as_array().cloned().unwrap_or_default();
    let has_history = history.as_array().map_or(false, |items| !items.is_empty());
    if has_history || !artifacts.is_empty() || !missions.is_empty() {
        content.push_str("\n## Estado e histórico da tarefa\n");
        content.push_str(&format!("Estado atual: {}\n", task.status));
        for transition in history.as_array().into_iter().flatten().rev().take(20).rev() {
            content.push_str(&format!(
                "- {} → {} · origem: {} · {}\n",
                transition["from"], transition["to"], transition["source"], transition["note"]
            ));
        }
        content.push_str("\n## Continuidade observada pelo Sentinela\n");
        content.push_str("Use os registros abaixo como histórico, não como garantia de que os arquivos continuam iguais. Confira os hashes atuais antes de editar.\n");
        for artifact in artifacts.iter().take(40) {
            content.push_str(&format!(
                "- {} · {} · antes: {} · depois: {} · validação: {}\n",
                artifact["path"].as_str().unwrap_or("?"),
                artifact["operation"].as_str().unwrap_or("operação"),
                artifact["before_sha256"].as_str().unwrap_or("ausente"),
                artifact["after_sha256"].as_str().unwrap_or("ausente"),
                artifact["validation_status"].as_str().unwrap_or("não verificado")
            ));
        }
        for mission in missions.iter().take(10) {
            content.push_str(&format!(
                "- Missão #{}: {} · {} · eventos: {}\n",
                mission["id"], mission["status"], mission["started_at"], mission["event_count"]
            ));
        }
    }
    Ok(json!({"success":true,"task":task,"packet":content,"history":history,"continuity":continuity}))
}

pub fn packet(id: i64) -> Result<Value, String> {
    context_packet(id)
}

pub fn create_handoff(id: i64) -> Result<Value, String> {
    let context = context_packet(id)?;
    let snapshot = serde_json::to_string(&context).map_err(|e| e.to_string())?;
    let conn = db().map_err(|e| e.to_string())?;
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let version: i64 = tx.query_row(
        "SELECT COALESCE(MAX(version),0)+1 FROM work_task_handoffs WHERE task_id=?1",
        [id], |row| row.get(0)
    ).map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO work_task_handoffs(task_id,version,snapshot_json) VALUES(?1,?2,?3)",
        params![id,version,snapshot]
    ).map_err(|e| e.to_string())?;
    let handoff_id = tx.last_insert_rowid();
    tx.commit().map_err(|e| e.to_string())?;
    Ok(json!({"success":true,"handoff_id":handoff_id,"task_id":id,"version":version,"snapshot":context}))
}

pub fn list_handoffs(id: i64) -> rusqlite::Result<Vec<Value>> {
    let conn = db()?;
    let mut stmt = conn.prepare(
        "SELECT id,version,snapshot_json,created_at FROM work_task_handoffs WHERE task_id=?1 ORDER BY version DESC LIMIT 50"
    )?;
    let rows = stmt.query_map([id], |row| {
        let raw: String = row.get(2)?;
        Ok(json!({
            "id": row.get::<_,i64>(0)?,
            "version": row.get::<_,i64>(1)?,
            "snapshot": serde_json::from_str::<Value>(&raw).unwrap_or(Value::Null),
            "created_at": row.get::<_,String>(3)?
        }))
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_packet_keeps_goal_and_selected_mode() {
        let task = WorkTask {
            id: 7, goal: "Implementar o módulo".into(), mode: "free".into(),
            scope: vec!["src/".into()], non_goals: vec!["Não refatorar o restante".into()],
            acceptance_criteria: vec!["cargo test passa".into()], required_checks: vec![],
            status: "prepared".into(), created_at: "now".into(), updated_at: "now".into(),
        };
        let packet = render_packet(&task);
        assert!(packet.contains("Implementar o módulo"));
        assert!(packet.contains("liberdade para escolher"));
        assert!(packet.contains("Não refatorar o restante"));
        assert!(packet.contains("não amplia permissões"));
    }

    #[test]
    fn status_transitions_follow_a_safe_lifecycle() {
        assert!(status_transition_allowed("prepared", "running"));
        assert!(status_transition_allowed("running", "partial"));
        assert!(status_transition_allowed("partial", "running"));
        assert!(status_transition_allowed("blocked", "needs_user"));
        assert!(!status_transition_allowed("completed", "running"));
        assert!(!status_transition_allowed("cancelled", "running"));
        assert!(!status_transition_allowed("prepared", "completed"));
    }

    #[test]
    fn rejects_empty_goal_and_unknown_mode() {
        assert!(create(CreateWorkTask {
            goal: " ".into(), mode: "guided".into(), scope: vec![], non_goals: vec![],
            acceptance_criteria: vec![], required_checks: vec![]
        }).is_err());
        assert!(create(CreateWorkTask {
            goal: "implementar".into(), mode: "automatic".into(), scope: vec![], non_goals: vec![],
            acceptance_criteria: vec![], required_checks: vec![]
        }).is_err());
    }
}
