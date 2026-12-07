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
        UPDATE work_tasks SET status='prepared' WHERE status='queued';"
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

pub fn packet(id: i64) -> Result<Value, String> {
    let task = get(id).map_err(|e| e.to_string())?
        .ok_or_else(|| "Tarefa não encontrada.".to_string())?;
    let content = render_packet(&task);
    Ok(json!({"success":true,"task":task,"packet":content}))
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
