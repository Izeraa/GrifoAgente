//! AntHAT — Task Intelligence do Grifo.
//! Gerencia tarefas/missões, ciclo de vida, persistência, contexto e continuidade.
//! Diferente de tasks.sqlite3, que guarda jobs internos do scheduler.
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

/// AntHAT owns the mission intent, lifecycle rules, persistence and continuity.

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkMode {
    Guided,
    Free,
}

impl WorkMode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "guided" => Ok(Self::Guided),
            "free" => Ok(Self::Free),
            _ => Err("Modo inválido: use guided ou free.".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MissionStatus {
    Prepared,
    Running,
    Partial,
    Blocked,
    Completed,
    Failed,
    Cancelled,
    NeedsUser,
}

impl MissionStatus {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "prepared" => Ok(Self::Prepared),
            "running" => Ok(Self::Running),
            "partial" => Ok(Self::Partial),
            "blocked" => Ok(Self::Blocked),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            "needs_user" => Ok(Self::NeedsUser),
            _ => Err("Estado de missão desconhecido.".into()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Prepared => "prepared",
            Self::Running => "running",
            Self::Partial => "partial",
            Self::Blocked => "blocked",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::NeedsUser => "needs_user",
        }
    }

    pub fn allows(self, next: Self) -> bool {
        use self::MissionStatus::*;
        match self {
            Prepared => matches!(next, Running | Cancelled | NeedsUser),
            Running => matches!(
                next,
                Partial | Blocked | Completed | Failed | Cancelled | NeedsUser
            ),
            Partial => matches!(next, Running | Blocked | Completed | Cancelled | NeedsUser),
            Blocked => matches!(next, Running | Cancelled | NeedsUser),
            Failed => matches!(next, Running | Cancelled),
            NeedsUser => matches!(next, Running | Cancelled),
            Completed | Cancelled => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissionIntent {
    pub goal: String,
    pub mode: WorkMode,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default)]
    pub non_goals: Vec<String>,
    #[serde(default)]
    pub acceptance_criteria: Vec<String>,
    #[serde(default)]
    pub required_checks: Vec<String>,
}

impl MissionIntent {
    pub fn validate(&self) -> Result<(), String> {
        if self.goal.trim().is_empty() {
            return Err("A missão precisa de um objetivo.".into());
        }
        if self.goal.len() > 16 * 1024 {
            return Err("O objetivo excede 16 KiB.".into());
        }
        for (name, values) in [
            ("scope", &self.scope),
            ("non_goals", &self.non_goals),
            ("acceptance_criteria", &self.acceptance_criteria),
            ("required_checks", &self.required_checks),
        ] {
            if values.len() > 128 {
                return Err(format!("A lista {name} excede 128 itens."));
            }
            if values.iter().any(|value| value.len() > 4096) {
                return Err(format!("Um item da lista {name} excede 4 KiB."));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissionControl {
    pub task_id: i64,
    /// Propriedade fixa do Grifo; executor é apenas um participante temporário.
    pub owner: String,
    pub status: MissionStatus,
    pub intent: MissionIntent,
}

impl MissionControl {
    pub fn validate(&self) -> Result<(), String> {
        if self.task_id <= 0 {
            return Err("task_id deve ser positivo.".into());
        }
        if self.owner != "grifo" {
            return Err("A missão deve pertencer ao Grifo.".into());
        }
        self.intent.validate()
    }

    pub fn can_transition_to(&self, next: MissionStatus) -> bool {
        self.status.allows(next)
    }
}

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const SCHEMA_VERSION: i64 = 2;
const SCHEMA_SQL: &str = "
CREATE TABLE work_tasks (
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
CREATE INDEX idx_work_tasks_status_id ON work_tasks(status,id);
CREATE TABLE work_task_status_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id INTEGER NOT NULL,
    from_status TEXT NOT NULL,
    to_status TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT 'user',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    FOREIGN KEY(task_id) REFERENCES work_tasks(id) ON DELETE CASCADE
);
CREATE INDEX idx_work_task_status_history_task ON work_task_status_history(task_id,id);
CREATE TABLE work_task_handoffs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id INTEGER NOT NULL,
    version INTEGER NOT NULL,
    snapshot_json TEXT NOT NULL,
    snapshot_sha256 TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    UNIQUE(task_id,version),
    FOREIGN KEY(task_id) REFERENCES work_tasks(id) ON DELETE CASCADE
);
CREATE INDEX idx_work_task_handoffs_task ON work_task_handoffs(task_id,version);
CREATE TRIGGER trg_work_task_handoffs_no_update
BEFORE UPDATE ON work_task_handoffs
BEGIN
    SELECT RAISE(ABORT, 'Handoff versionado é somente leitura');
END;
CREATE TRIGGER trg_work_task_handoffs_no_delete
BEFORE DELETE ON work_task_handoffs
BEGIN
    SELECT RAISE(ABORT, 'Handoff versionado não pode ser excluído');
END;
";

fn db() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::storage::paths::data_file(
        crate::storage::paths::DB_WORK_TASKS,
    ))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

pub fn initialize() -> rusqlite::Result<()> {
    let conn = db()?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == SCHEMA_VERSION {
        return validate_schema(&conn);
    }
    if version == 1 {
        migrate_v1_to_v2(&conn)?;
        return validate_schema(&conn);
    }
    if version != 0 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let objects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
        [], |row| row.get(0)
    )?;
    if objects != 0 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    conn.execute_batch(&format!(
        "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
    ))?;
    validate_schema(&conn)
}

fn migrate_v1_to_v2(conn: &Connection) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "ALTER TABLE work_task_handoffs
         ADD COLUMN snapshot_sha256 TEXT NOT NULL DEFAULT '';","
    )?;
    let rows = {
        let mut statement =
            tx.prepare("SELECT id,snapshot_json FROM work_task_handoffs ORDER BY id")?;
        let mapped = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        mapped.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (id, raw) in rows {
        let digest = Sha256::digest(raw.as_bytes());
        let hash = format!("{digest:x}");
        tx.execute(
            "UPDATE work_task_handoffs SET snapshot_sha256=?1 WHERE id=?2",
            params![hash, id],
        )?;
    }
    tx.execute_batch(
        "CREATE TRIGGER trg_work_task_handoffs_no_update
         BEFORE UPDATE ON work_task_handoffs
         BEGIN
             SELECT RAISE(ABORT, 'Handoff versionado é somente leitura');
         END;
         CREATE TRIGGER trg_work_task_handoffs_no_delete
         BEFORE DELETE ON work_task_handoffs
         BEGIN
             SELECT RAISE(ABORT, 'Handoff versionado não pode ser excluído');
         END;",
    )?;
    tx.execute_batch("PRAGMA user_version=2;")?;
    tx.commit()
}

fn validate_schema(conn: &Connection) -> rusqlite::Result<()> {
    for table in [
        "work_tasks",
        "work_task_status_history",
        "work_task_handoffs",
    ] {
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [table],
            |row| row.get(0),
        )?;
        if exists != 1 {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    let hash_column: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('work_task_handoffs') WHERE name='snapshot_sha256'",
        [],
        |row| row.get(0),
    )?;
    let protection_triggers: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='trigger' AND name IN ('trg_work_task_handoffs_no_update','trg_work_task_handoffs_no_delete')",
        [],
        |row| row.get(0),
    )?;
    if hash_column != 1 || protection_triggers != 2 {
        return Err(rusqlite::Error::InvalidQuery);
    }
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

fn default_mode() -> String {
    "guided".to_string()
}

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
        if value.is_empty() {
            continue;
        }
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

/// Os modos de chat DIF e LEGO são variações com ferramentas do modo livre: para o banco de
/// tarefas (contrato `guided|free`, sem migração) valem como `free`.
fn task_mode_for(chat_mode: &str) -> String {
    let mode = chat_mode.trim().to_ascii_lowercase();
    match mode.as_str() {
        "dif" | "lego" => "free".to_string(),
        _ => mode,
    }
}

pub fn create(input: CreateWorkTask) -> Result<WorkTask, String> {
    let goal = input.goal.trim();
    if goal.is_empty() || goal.len() > 5000 {
        return Err("O objetivo precisa ter entre 1 e 5.000 caracteres.".into());
    }
    let mode = task_mode_for(&input.mode);
    let intent = MissionIntent {
        goal: goal.to_string(),
        mode: WorkMode::parse(&mode)?,
        scope: input.scope.clone(),
        non_goals: input.non_goals.clone(),
        acceptance_criteria: input.acceptance_criteria.clone(),
        required_checks: input.required_checks.clone(),
    };
    intent.validate()?;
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
        params![
            goal,
            mode,
            scope_json,
            non_goals_json,
            acceptance_json,
            checks_json
        ],
    )
    .map_err(|e| e.to_string())?;
    get(conn.last_insert_rowid())
        .map_err(|e| e.to_string())?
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
    db()?
        .query_row(&format!("{SELECT_TASK} WHERE id=?1"), [id], from_row)
        .optional()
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
    match (MissionStatus::parse(from), MissionStatus::parse(to)) {
        (Ok(current), Ok(next)) => current.allows(next),
        _ => false,
    }
}

pub fn set_status(id: i64, status: &str, note: &str) -> Result<WorkTask, String> {
    set_status_with_source(id, status, note, "user")
}

pub fn set_status_with_source(
    id: i64,
    status: &str,
    note: &str,
    source: &str,
) -> Result<WorkTask, String> {
    const VALID: &[&str] = &[
        "prepared",
        "running",
        "partial",
        "blocked",
        "completed",
        "failed",
        "cancelled",
        "needs_user",
    ];
    if !matches!(source, "user" | "sentinel") {
        return Err("Origem de transição inválida.".into());
    }
    let next = status.trim().to_ascii_lowercase();
    if !VALID.contains(&next.as_str()) {
        return Err("Estado inválido.".into());
    }
    let note = note.trim();
    if note.len() > 2000 {
        return Err("A observação aceita no máximo 2.000 caracteres.".into());
    }
    let mut conn = db().map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let current: Option<String> = tx
        .query_row("SELECT status FROM work_tasks WHERE id=?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    let current = current.ok_or_else(|| "Tarefa não encontrada.".to_string())?;
    if !status_transition_allowed(&current, &next) {
        return Err(format!(
            "Transição de '{}' para '{}' não permitida.",
            current, next
        ));
    }
    tx.execute(
        "UPDATE work_tasks SET status=?1, updated_at=datetime('now') WHERE id=?2",
        params![next, id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute("INSERT INTO work_task_status_history(task_id,from_status,to_status,note,source) VALUES(?1,?2,?3,?4,?5)", params![id, current, next, note, source]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    get(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Tarefa atualizada, mas não pôde ser recuperada.".into())
}
pub fn status_history(id: i64) -> rusqlite::Result<Vec<Value>> {
    let conn = db()?;
    let mut stmt = conn.prepare(
        "SELECT from_status,to_status,note,source,created_at FROM work_task_status_history WHERE task_id=?1 ORDER BY id"
    )?;
    let rows = stmt.query_map([id], |row| {
        Ok(json!({
            "from": row.get::<_, String>(0)?,
            "to": row.get::<_, String>(1)?,
            "note": row.get::<_, String>(2)?,
            "source": row.get::<_, String>(3)?,
            "created_at": row.get::<_, String>(4)?
        }))
    })?;
    rows.collect()
}

fn render_packet(task: &WorkTask) -> String {
    let bullets = |items: &[String], empty: &str| {
        if items.is_empty() {
            format!("- {empty}\n")
        } else {
            items
                .iter()
                .map(|item| format!("- {item}\n"))
                .collect::<String>()
        }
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

fn goal_terms(goal: &str) -> Vec<String> {
    const STOPWORDS: &[&str] = &[
        "para", "como", "com", "que", "mais", "menos", "sobre", "pelo", "pela", "pelos", "pelas",
        "dos", "das", "uma", "uns", "nas", "nos", "por", "entre", "este", "esta", "isso", "essa",
        "esse", "ainda", "onde",
    ];
    let mut terms = Vec::new();
    for raw in goal.split(|c: char| !c.is_alphanumeric() && c != '_') {
        let term = raw.trim().to_lowercase();
        if term.chars().count() >= 4
            && !STOPWORDS.contains(&term.as_str())
            && !terms.contains(&term)
        {
            terms.push(term);
        }
    }
    terms.truncate(24);
    terms
}

/// Recupera apenas mapas já cadastrados e estado Git atual. Não varre nem modifica o projeto.
fn retrieve_project_context(workspace: &str, goal: &str) -> Value {
    let terms = goal_terms(goal);
    let indexed_symbols = crate::system::workspace::projects::search_symbols(workspace, &terms, 24)
        .unwrap_or_else(|_| json!({"success":false,"symbols":[]}));
    let mut candidates: Vec<(usize, String, String)> = Vec::new();
    let tree_list = crate::system::tree::list().unwrap_or_else(|_| json!({"trees":[]}));
    if let Some(names) = tree_list["trees"].as_array() {
        for name in names.iter().filter_map(Value::as_str).take(40) {
            if let Ok(manifest) = crate::system::tree::manifest(name) {
                let text = manifest["manifest"].as_str().unwrap_or("").to_string();
                let haystack = format!("{} {}", name, text).to_lowercase();
                let score = terms
                    .iter()
                    .filter(|term| haystack.contains(term.as_str()))
                    .count();
                candidates.push((score, name.to_string(), text));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut sections = Vec::new();
    let mut remaining = 10_000usize;
    for (score, name, manifest) in candidates.into_iter().filter(|item| item.0 > 0).take(3) {
        if remaining == 0 {
            break;
        }
        let mut excerpt = String::new();
        for line in manifest.lines() {
            if excerpt.len() + line.len() + 1 > remaining {
                break;
            }
            excerpt.push_str(line);
            excerpt.push('\n');
        }
        remaining = remaining.saturating_sub(excerpt.len());
        sections.push(json!({"tree":name,"keyword_matches":score,"manifest_excerpt":excerpt}));
    }

    let git_status = crate::system::git::inspect(workspace, "status", 1)
        .ok()
        .and_then(|v| v["output"].as_str().map(str::to_string));
    let git_log = crate::system::git::inspect(workspace, "log", 8)
        .ok()
        .and_then(|v| v["commits"].as_str().map(str::to_string));

    json!({
        "retrieval":"read_only",
        "workspace_git_status":git_status,
        "recent_git_commits":git_log,
        "tree_candidates":sections,
        "tree_catalog_count":tree_list["trees"].as_array().map_or(0, |v| v.len()),
        "logical_indices":crate::indices::search(workspace, &terms, 16).unwrap_or_else(|_| json!({"matches":[]})),
        "indexed_project_symbols":indexed_symbols["symbols"],
        "notes":[
            "O catálogo lógico é independente dos mapas visuais; associações de arquivos também podem ficar desatualizadas e devem ser conferidas no workspace.",
            "Índices identificam divisões lógicas; não deduza caminhos nem dependências a partir do código §.",
            "Mapas da Árvore são dados cadastrados e podem estar desatualizados em relação aos arquivos.",
            "A seleção usa correspondência lexical simples; não é busca semântica.",
            "Nenhum índice foi reconstruído e nenhum arquivo do projeto foi alterado.",
            "Se não houver correspondências, isso significa contexto não encontrado, não que o projeto não tenha a informação."
        ]
    })
}

pub fn context_packet_with_workspace(id: i64, workspace: Option<&str>) -> Result<Value, String> {
    let task = get(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Tarefa não encontrada.".to_string())?;
    let history = status_history(id).map_err(|e| e.to_string())?;
    let continuity = crate::sentinel::task_continuity(id).map_err(|e| e.to_string())?;
    let mut content = render_packet(&task);
    let artifacts = continuity["artifacts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let missions = continuity["missions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let events = continuity["events"].as_array().cloned().unwrap_or_default();
    if !history.is_empty() || !artifacts.is_empty() || !missions.is_empty() || !events.is_empty() {
        content.push_str("\n## Estado e histórico da tarefa\n");
        content.push_str(&format!("Estado atual: {}\n", task.status));
        for transition in history.iter().take(20) {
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
                artifact["validation_status"]
                    .as_str()
                    .unwrap_or("não verificado")
            ));
        }
        for mission in missions.iter().take(10) {
            content.push_str(&format!(
                "- Missão #{}: {} · {} · eventos: {} · executor: {}/{}\n",
                mission["id"],
                mission["status"],
                mission["started_at"],
                mission["event_count"],
                mission["executor_provider"],
                mission["executor_model"]
            ));
        }
        content.push_str("\n## Eventos observados\n");
        for event in events.iter().take(40) {
            content.push_str(&format!(
                "- Evento #{} · ferramenta: {} · estado: {} · {} · resultado com {} caracteres\n",
                event["id"],
                event["tool"],
                event["status"],
                event["created_at"],
                event["result_chars"]
            ));
        }
    }
    let project_context = workspace.map(|root| retrieve_project_context(root, &task.goal));
    if let Some(context) = &project_context {
        content.push_str("\n## Contexto recuperado do projeto (somente leitura)\n");
        content.push_str("O Grifo selecionou informações existentes por correspondência lexical com o objetivo. Trate cada fonte conforme suas notas e confirme no workspace antes de editar.\n");
        content.push_str(&serde_json::to_string_pretty(context).unwrap_or_else(|_| "{}".into()));
        content.push('\n');
    } else {
        content.push_str("\n## Contexto adicional do projeto\nNão foi possível recuperar a pasta de trabalho nesta chamada; não presuma que mapas, Git ou índices foram consultados.\n");
    }
    let historical_context = workspace
        .map(|root| crate::history_memory::search_conversations(root, &goal_terms(&task.goal)));
    let context_audit = if let (Some(root), Some(historical)) =
        (workspace, historical_context.as_ref())
    {
        match crate::history_memory::record_context_audit(root, id, &task.goal, historical) {
            Ok(record) => Some(json!({
                "historical_memory": historical,
                "audit_recorded": true,
                "audit": record,
                "audit_location": "Documentos/GrifoAgente/<projeto>/Contextos/Contextos_Enviados"
            })),
            Err(error) => Some(json!({
                "historical_memory": historical,
                "audit_recorded": false,
                "audit_error": error
            })),
        }
    } else {
        None
    };
    if let Some(historical) = &historical_context {
        content.push_str("\n## Memória histórica consultada (não verificada)\n");
        content.push_str("O conteúdo abaixo vem de conversas antigas. Ele registra afirmações e decisões passadas, não fatos automaticamente confirmados. Decisões antigas podem ter sido abandonadas; valide-as no projeto atual.\n");
        content.push_str(&serde_json::to_string_pretty(historical).unwrap_or_else(|_| "{}".into()));
        content.push('\n');
        content.push_str("Se uma informação histórica importante estiver ausente, solicite ao Grifo a expansão do contexto em vez de presumir que ela não existe.\n");
    }
    Ok(
        json!({"success":true,"task":task,"packet":content,"history":history,"continuity":continuity,"project_context":project_context,"historical_context":historical_context,"context_audit":context_audit}),
    )
}

pub fn context_packet(id: i64) -> Result<Value, String> {
    context_packet_with_workspace(id, None)
}

pub fn packet(id: i64) -> Result<Value, String> {
    context_packet(id)
}

pub fn create_handoff_with_workspace(id: i64, workspace: Option<&str>) -> Result<Value, String> {
    let context = context_packet_with_workspace(id, workspace)?;
    crate::handoff::create_from_context(id, context)
}

pub fn list_handoffs(id: i64) -> rusqlite::Result<Vec<Value>> {
    crate::handoff::list(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goal_terms_are_bounded_and_ignore_short_words() {
        let terms = goal_terms("Criar módulo Rust para memória SQLite e API HTTP");
        assert!(terms.contains(&"módulo".to_string()));
        assert!(terms.contains(&"memória".to_string()));
        assert!(!terms.contains(&"para".to_string()));
        assert!(goal_terms(&"palavra ".repeat(100)).len() <= 24);
    }

    #[test]
    fn task_packet_keeps_goal_and_selected_mode() {
        let task = WorkTask {
            id: 7,
            goal: "Implementar o módulo".into(),
            mode: "free".into(),
            scope: vec!["src/".into()],
            non_goals: vec!["Não refatorar o restante".into()],
            acceptance_criteria: vec!["cargo test passa".into()],
            required_checks: vec![],
            status: "prepared".into(),
            created_at: "now".into(),
            updated_at: "now".into(),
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
    fn dif_and_lego_chat_modes_are_stored_as_free_tasks() {
        assert_eq!(task_mode_for("dif"), "free");
        assert_eq!(task_mode_for(" LEGO "), "free");
        assert_eq!(task_mode_for("free"), "free");
        assert_eq!(task_mode_for("guided"), "guided");
        // modo desconhecido continua sendo rejeitado por WorkMode::parse
        assert!(WorkMode::parse(&task_mode_for("automatic")).is_err());
        assert!(WorkMode::parse(&task_mode_for("dif")).is_ok());
    }

    #[test]
    fn rejects_empty_goal_and_unknown_mode() {
        assert!(create(CreateWorkTask {
            goal: " ".into(),
            mode: "guided".into(),
            scope: vec![],
            non_goals: vec![],
            acceptance_criteria: vec![],
            required_checks: vec![]
        })
        .is_err());
        assert!(create(CreateWorkTask {
            goal: "implementar".into(),
            mode: "automatic".into(),
            scope: vec![],
            non_goals: vec![],
            acceptance_criteria: vec![],
            required_checks: vec![]
        })
        .is_err());
    }

    #[test]
    fn creates_versioned_work_tasks_database_and_persists_a_task() {
        let _dir = crate::storage::paths::TestDataDir::new("work-tasks-schema");
        initialize().unwrap();
        let conn = db().unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(conn);
        let task = create(CreateWorkTask {
            goal: "Validar banco de tarefas".into(),
            mode: "guided".into(),
            scope: vec!["src/".into()],
            non_goals: vec![],
            acceptance_criteria: vec!["testes passam".into()],
            required_checks: vec![],
        })
        .unwrap();
        assert_eq!(task.goal, "Validar banco de tarefas");
        let conn = db().unwrap();
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn migrates_v1_handoffs_and_backfills_snapshot_hashes() {
        let _dir = crate::storage::paths::TestDataDir::new("work-tasks-migrate-v1");
        let conn = db().unwrap();
        conn.execute_batch(
            r#"CREATE TABLE work_tasks(id INTEGER PRIMARY KEY);
               CREATE TABLE work_task_status_history(id INTEGER PRIMARY KEY);
               CREATE TABLE work_task_handoffs(
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   task_id INTEGER NOT NULL,
                   version INTEGER NOT NULL,
                   snapshot_json TEXT NOT NULL,
                   created_at TEXT NOT NULL DEFAULT(datetime('now')),
                   UNIQUE(task_id,version)
               );
               INSERT INTO work_task_handoffs(task_id,version,snapshot_json)
               VALUES(41,1,'{"legacy":true}');
               PRAGMA user_version=1;"#,
        )
        .unwrap();
        drop(conn);

        initialize().expect("schema v1 deve migrar para v2");
        let conn = db().unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 2);
        let (raw, hash): (String, String) = conn
            .query_row(
                "SELECT snapshot_json,snapshot_sha256 FROM work_task_handoffs WHERE task_id=41 AND version=1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        let digest = Sha256::digest(raw.as_bytes());
        assert_eq!(hash, format!("{digest:x}"));
        assert_eq!(raw, r#"{"legacy":true}"#);
        assert!(conn
            .execute(
                "UPDATE work_task_handoffs SET snapshot_json='{}' WHERE task_id=41",
                [],
            )
            .is_err());
        assert!(conn
            .execute("DELETE FROM work_task_handoffs WHERE task_id=41", [],)
            .is_err());
    }

    #[test]
    fn refuses_unknown_nonempty_work_tasks_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("work-tasks-unknown");
        let conn = db().unwrap();
        conn.execute_batch("CREATE TABLE preserve_me(value TEXT NOT NULL); INSERT INTO preserve_me VALUES('keep');").unwrap();
        drop(conn);
        assert!(initialize().is_err());
        let conn = db().unwrap();
        let value: String = conn
            .query_row("SELECT value FROM preserve_me", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "keep");
    }
}
