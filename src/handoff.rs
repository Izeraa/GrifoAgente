//! Contrato canônico de transferência de missão, independente do executor.
//!
//! Este módulo define e persiste a continuidade canônica das missões.
//! O JSON é independente do executor; projeções textuais são adaptadores,
//! não a fonte de verdade. O AntHAT continua responsável pelo ciclo de vida.

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const HANDOFF_SCHEMA_VERSION: u32 = 1;
pub const HANDOFF_FORMAT: &str = "grifo.handoff";

pub(crate) fn snapshot_sha256(snapshot_json: &str) -> String {
    Sha256::digest(snapshot_json.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join("")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceOrigin {
    Human,
    ToolObservation,
    ExecutorDeclaration,
    HistoricalRecord,
    GrifoInference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub description: String,
    pub origin: EvidenceOrigin,
    #[serde(default)]
    pub source_ref: Option<String>,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissionDecision {
    pub decision: String,
    #[serde(default)]
    pub rationale: String,
    pub origin: EvidenceOrigin,
    #[serde(default)]
    pub source_ref: Option<String>,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtifactReference {
    pub path: String,
    #[serde(default)]
    pub before_sha256: Option<String>,
    #[serde(default)]
    pub after_sha256: Option<String>,
    #[serde(default)]
    pub validation_status: Option<String>,
    #[serde(default)]
    pub operation: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecutorIdentity {
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandoffMission {
    /// Identificador da tarefa já persistida pelo Grifo.
    pub task_id: i64,
    /// Identificador opcional da missão observada pelo Sentinela.
    #[serde(default)]
    pub mission_id: Option<i64>,
    /// O proprietário da missão é o Grifo, não o executor.
    pub owner: String,
    pub goal: String,
    pub mode: String,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default)]
    pub non_goals: Vec<String>,
    #[serde(default)]
    pub acceptance_criteria: Vec<String>,
    #[serde(default)]
    pub required_checks: Vec<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandoffSnapshot {
    pub format: String,
    pub schema_version: u32,
    pub task: HandoffMission,
    pub created_at: String,
    #[serde(default)]
    pub previous_executor: Option<ExecutorIdentity>,
    #[serde(default)]
    pub progress_summary: String,
    #[serde(default)]
    pub completed_items: Vec<String>,
    #[serde(default)]
    pub pending_items: Vec<String>,
    #[serde(default)]
    pub blockers: Vec<String>,
    #[serde(default)]
    pub evidence: Vec<EvidenceRecord>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactReference>,
    #[serde(default)]
    pub context_refs: Vec<String>,
    /// Decisões explícitas preservadas na continuidade da missão.
    #[serde(default)]
    pub decisions: Vec<MissionDecision>,
    /// Contexto estruturado de origem; nunca é um prompt de executor.
    #[serde(default)]
    pub context: Option<Value>,
}

impl HandoffSnapshot {
    /// Valida invariantes mínimas antes de persistir ou transferir o snapshot.
    pub fn validate(&self) -> Result<(), String> {
        if self.format != HANDOFF_FORMAT {
            return Err("Formato de Handoff desconhecido.".into());
        }
        if self.schema_version != HANDOFF_SCHEMA_VERSION {
            return Err(format!(
                "Versão de schema incompatível: {} (esperada {}).",
                self.schema_version, HANDOFF_SCHEMA_VERSION
            ));
        }
        if self.task.task_id <= 0 {
            return Err("task_id deve ser positivo.".into());
        }
        if self.task.owner.trim() != "grifo" {
            return Err("A missão deve permanecer sob propriedade do Grifo.".into());
        }
        if self.task.goal.trim().is_empty() {
            return Err("O objetivo da missão não pode ficar vazio.".into());
        }
        if self.created_at.trim().is_empty() {
            return Err("created_at é obrigatório.".into());
        }
        if self.task.scope.len() > 128
            || self.task.non_goals.len() > 128
            || self.task.acceptance_criteria.len() > 128
            || self.task.required_checks.len() > 128
            || self.evidence.len() > 512
            || self.artifacts.len() > 512
            || self.context_refs.len() > 512
        {
            return Err("O snapshot excede os limites de coleções.".into());
        }
        Ok(())
    }

    /// Constrói o contrato canônico a partir do contexto reunido pelo AntHAT.
    /// Campos de apresentação, como o packet em Markdown, não são copiados.
    fn from_context(context: &Value, created_at: String) -> Result<Self, String> {
        let task = context
            .get("task")
            .ok_or_else(|| "O contexto não contém a missão.".to_string())?;
        let task_id = task
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| "A missão não contém um task_id válido.".to_string())?;
        let goal = task
            .get("goal")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let mode = task
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("guided")
            .to_string();
        let status = task
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("prepared")
            .to_string();
        let continuity = context.get("continuity").cloned().unwrap_or(Value::Null);
        // task_continuity ordena missões do Sentinela por id decrescente;
        // a primeira é a execução mais recente conhecida.
        let latest_mission = continuity
            .get("missions")
            .and_then(Value::as_array)
            .and_then(|missions| missions.first());
        let mission_id = latest_mission
            .and_then(|mission| mission.get("id"))
            .and_then(Value::as_i64);
        let previous_executor = latest_mission.and_then(|mission| {
            let provider = mission.get("executor_provider")?.as_str()?.trim();
            let model = mission.get("executor_model")?.as_str()?.trim();
            if provider.is_empty() || model.is_empty() {
                return None;
            }
            Some(ExecutorIdentity {
                provider: provider.to_string(),
                model: model.to_string(),
            })
        });

        let artifacts = continuity
            .get("artifacts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let path = item.get("path").and_then(Value::as_str)?.trim();
                if path.is_empty() {
                    return None;
                }
                Some(ArtifactReference {
                    path: path.to_string(),
                    before_sha256: item
                        .get("before_sha256")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    after_sha256: item
                        .get("after_sha256")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    validation_status: item
                        .get("validation_status")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    operation: item
                        .get("operation")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    state: item
                        .get("state")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    size_bytes: item.get("size_bytes").and_then(Value::as_i64),
                })
            })
            .collect();

        let evidence = continuity
            .get("events")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|event| {
                let id = event.get("id").and_then(Value::as_i64);
                let tool = event
                    .get("tool")
                    .and_then(Value::as_str)
                    .unwrap_or("ferramenta");
                let status = event
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("registrado");
                let created = event
                    .get("created_at")
                    .and_then(Value::as_str)
                    .unwrap_or("data desconhecida");
                let summary = event
                    .get("summary")
                    .and_then(Value::as_str)
                    .unwrap_or("sem resumo");
                EvidenceRecord {
                    description: format!(
                        "Evento observado: {tool}; estado: {status}; registro: {created}; resumo: {summary}."
                    ),
                    origin: EvidenceOrigin::ToolObservation,
                    source_ref: id.map(|value| format!("sentinel:event:{value}")),
                    verified: false,
                }
            })
            .collect();

        let string_list = |key: &str| -> Vec<String> {
            context
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        };
        let string_field = |key: &str| -> Vec<String> {
            task.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        };
        let structured_context = json!({
            "status_history": context.get("history").cloned().unwrap_or_else(|| json!([])),
            "sentinel_continuity": continuity,
            "project_context": context.get("project_context").cloned().unwrap_or(Value::Null),
            "historical_context": context.get("historical_context").cloned().unwrap_or(Value::Null),
            "context_audit": context.get("context_audit").cloned().unwrap_or(Value::Null)
        });

        // Decisões são parte da continuidade da missão. Se o contexto trouxer
        // esse campo em formato inválido, falhamos explicitamente em vez de
        // descartar decisões silenciosamente e persistir um snapshot incompleto.
        let decisions: Vec<MissionDecision> = context
            .get("decisions")
            .filter(|value| !value.is_null())
            .map(|value| {
                serde_json::from_value(value.clone())
                    .map_err(|error| format!("Decisões do contexto inválidas: {error}"))
            })
            .transpose()?
            .unwrap_or_default();

        let snapshot = Self {
            format: HANDOFF_FORMAT.to_string(),
            schema_version: HANDOFF_SCHEMA_VERSION,
            task: HandoffMission {
                task_id,
                mission_id,
                owner: "grifo".to_string(),
                goal,
                mode,
                scope: string_field("scope"),
                non_goals: string_field("non_goals"),
                acceptance_criteria: string_field("acceptance_criteria"),
                required_checks: string_field("required_checks"),
                status,
            },
            created_at,
            previous_executor,
            progress_summary: String::new(),
            completed_items: string_list("completed_items"),
            pending_items: string_list("pending_items"),
            blockers: string_list("blockers"),
            evidence,
            artifacts,
            context_refs: Vec::new(),
            decisions,
            context: Some(structured_context),
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    /// Projeta o contrato em texto neutro, sem instruções específicas de modelo.
    pub fn render_text(&self) -> String {
        let mut output = format!(
            "# Continuidade da missão #{}\n\nProprietário: Grifo\nObjetivo: {}\nModo: {}\nEstado: {}\n",
            self.task.task_id, self.task.goal, self.task.mode, self.task.status
        );
        let mut append_list = |title: &str, values: &[String]| {
            if !values.is_empty() {
                output.push_str(&format!("\n## {title}\n"));
                for value in values {
                    output.push_str(&format!("- {value}\n"));
                }
            }
        };
        append_list("Escopo", &self.task.scope);
        append_list("Fora do escopo", &self.task.non_goals);
        append_list("Critérios de aceitação", &self.task.acceptance_criteria);
        append_list("Verificações necessárias", &self.task.required_checks);
        append_list("Concluído", &self.completed_items);
        append_list("Pendente", &self.pending_items);
        append_list("Bloqueios", &self.blockers);
        drop(append_list);
        if let Some(executor) = &self.previous_executor {
            output.push_str(&format!(
                "\nExecutor anterior: {}/{}\n",
                executor.provider, executor.model
            ));
        }
        if !self.progress_summary.trim().is_empty() {
            output.push_str(&format!(
                "\nResumo do progresso: {}\n",
                self.progress_summary
            ));
        }
        if !self.decisions.is_empty() {
            output.push_str("\n## Decisões registradas\n");
            for decision in &self.decisions {
                output.push_str(&format!("- {}\n", decision.decision));
                if !decision.rationale.trim().is_empty() {
                    output.push_str(&format!("  Motivo: {}\n", decision.rationale));
                }
            }
        }
        if !self.evidence.is_empty() {
            output.push_str("\n## Evidências registradas\n");
            for item in &self.evidence {
                output.push_str(&format!("- {}\n", item.description));
            }
        }
        if !self.artifacts.is_empty() {
            output.push_str("\n## Artefatos\n");
            for item in &self.artifacts {
                output.push_str(&format!(
                    "- {} · antes: {} · depois: {} · validação: {}\n",
                    item.path,
                    item.before_sha256.as_deref().unwrap_or("não registrado"),
                    item.after_sha256.as_deref().unwrap_or("não registrado"),
                    item.validation_status
                        .as_deref()
                        .unwrap_or("não verificada")
                ));
            }
        }
        if let Some(context) = &self.context {
            output.push_str("\n## Contexto estruturado adicional\n");
            output.push_str(&serde_json::to_string_pretty(context).unwrap_or_else(|_| "{}".into()));
            output.push('\n');
        }
        output
    }
}

fn db() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::storage::paths::data_file(
        crate::storage::paths::DB_WORK_TASKS,
    ))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

/// Persiste um snapshot canônico e imutável. A versão no SQLite é independente
/// da versão do schema contida no JSON.
pub fn create_from_context(task_id: i64, context: Value) -> Result<Value, String> {
    if task_id <= 0 {
        return Err("task_id deve ser positivo.".into());
    }
    let mut conn = db().map_err(|error| error.to_string())?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let created_at: String = tx
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |row| {
            row.get(0)
        })
        .map_err(|error| error.to_string())?;
    let snapshot = HandoffSnapshot::from_context(&context, created_at)?;
    if snapshot.task.task_id != task_id {
        return Err("O task_id do contexto não corresponde à missão solicitada.".into());
    }
    let snapshot_json = serde_json::to_string(&snapshot).map_err(|error| error.to_string())?;
    let snapshot_sha256 = snapshot_sha256(&snapshot_json);
    let version: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(version),0)+1 FROM work_task_handoffs WHERE task_id=?1",
            [task_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    tx.execute(
        "INSERT INTO work_task_handoffs(task_id,version,snapshot_json,snapshot_sha256) VALUES(?1,?2,?3,?4)",
        params![task_id, version, snapshot_json, snapshot_sha256],
    )
    .map_err(|error| error.to_string())?;
    let handoff_id = tx.last_insert_rowid();
    tx.commit().map_err(|error| error.to_string())?;
    let text_context = snapshot.render_text();
    Ok(json!({
        "success": true,
        "handoff_id": handoff_id,
        "task_id": task_id,
        "version": version,
        "snapshot": snapshot,
        "text_context": text_context
    }))
}

/// Recupera e valida uma versão usando a conexão fornecida.
fn get_version_from(
    conn: &Connection,
    task_id: i64,
    version: i64,
) -> Result<Option<HandoffSnapshot>, String> {
    if task_id <= 0 || version <= 0 {
        return Err("task_id e version devem ser positivos.".into());
    }
    let raw: Option<(String, String)> = conn
        .query_row(
            "SELECT snapshot_json,snapshot_sha256 FROM work_task_handoffs WHERE task_id=?1 AND version=?2",
            params![task_id, version],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some((raw, stored_hash)) = raw else {
        return Ok(None);
    };
    if stored_hash != snapshot_sha256(&raw) {
        return Err(format!(
            "Integridade do Handoff comprometida: SHA-256 divergente para tarefa {task_id}, versão {version}."
        ));
    }
    let snapshot: HandoffSnapshot = serde_json::from_str(&raw).map_err(|error| {
        format!("Snapshot legado ou inválido; leitura canônica indisponível: {error}")
    })?;
    snapshot.validate()?;
    if snapshot.task.task_id != task_id {
        return Err("O task_id do snapshot não corresponde ao registro.".into());
    }
    Ok(Some(snapshot))
}

/// Recupera uma versão exata sem alterar o histórico persistido.
pub fn get_version(task_id: i64, version: i64) -> Result<Option<HandoffSnapshot>, String> {
    let conn = db().map_err(|error| error.to_string())?;
    get_version_from(&conn, task_id, version)
}

/// Projeta um snapshot canônico para formatos comuns de transporte.
/// O formato interno permanece inalterado e não contém instruções de fornecedor.
fn render_snapshot(
    snapshot: &HandoffSnapshot,
    task_id: i64,
    version: i64,
    format: &str,
) -> Result<Value, String> {
    let normalized = format.trim().to_ascii_lowercase();
    let content = match normalized.as_str() {
        "json" => serde_json::to_value(snapshot).map_err(|error| error.to_string())?,
        "text" => json!(snapshot.render_text()),
        "messages" => json!([{
            "role": "user",
            "content": snapshot.render_text()
        }]),
        _ => return Err("Formato de projeção desconhecido. Use json, text ou messages.".into()),
    };
    Ok(json!({
        "success": true,
        "task_id": task_id,
        "version": version,
        "format": normalized,
        "content": content
    }))
}

pub fn render_version(task_id: i64, version: i64, format: &str) -> Result<Option<Value>, String> {
    let conn = db().map_err(|error| error.to_string())?;
    let Some(snapshot) = get_version_from(&conn, task_id, version)? else {
        return Ok(None);
    };
    render_snapshot(&snapshot, task_id, version, format).map(Some)
}

/// Lê snapshots novos e legados sem reinterpretar nem sobrescrever o histórico.
pub fn list(task_id: i64) -> rusqlite::Result<Vec<Value>> {
    let conn = db()?;
    let mut stmt = conn.prepare(
        "SELECT id,version,snapshot_json,snapshot_sha256,created_at FROM work_task_handoffs WHERE task_id=?1 ORDER BY version DESC LIMIT 50"
    )?;
    let rows = stmt.query_map([task_id], |row| {
        let raw: String = row.get(2)?;
        let stored_hash: String = row.get(3)?;
        let integrity = if stored_hash == snapshot_sha256(&raw) {
            "valid"
        } else {
            "mismatch"
        };
        Ok(json!({
            "id": row.get::<_, i64>(0)?,
            "version": row.get::<_, i64>(1)?,
            "snapshot": serde_json::from_str::<Value>(&raw).unwrap_or(Value::Null),
            "snapshot_sha256": stored_hash,
            "integrity": integrity,
            "created_at": row.get::<_, String>(4)?
        }))
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> HandoffSnapshot {
        HandoffSnapshot {
            format: HANDOFF_FORMAT.into(),
            schema_version: HANDOFF_SCHEMA_VERSION,
            task: HandoffMission {
                task_id: 7,
                mission_id: None,
                owner: "grifo".into(),
                goal: "Separar os módulos".into(),
                mode: "guided".into(),
                scope: vec![],
                non_goals: vec![],
                acceptance_criteria: vec![],
                required_checks: vec![],
                status: "prepared".into(),
            },
            created_at: "2026-12-09T00:00:00Z".into(),
            previous_executor: None,
            progress_summary: String::new(),
            completed_items: vec![],
            pending_items: vec![],
            blockers: vec![],
            evidence: vec![],
            artifacts: vec![],
            context_refs: vec![],
            decisions: vec![],
            context: None,
        }
    }

    fn test_connection() -> Connection {
        let conn = Connection::open_in_memory().expect("banco em memória");
        conn.execute_batch(
            "CREATE TABLE work_task_handoffs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id INTEGER NOT NULL,
                version INTEGER NOT NULL,
                snapshot_json TEXT NOT NULL,
                snapshot_sha256 TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT(datetime('now')),
                UNIQUE(task_id, version)
            );
            CREATE TRIGGER trg_work_task_handoffs_no_update
            BEFORE UPDATE ON work_task_handoffs BEGIN
                SELECT RAISE(ABORT, 'read only');
            END;
            CREATE TRIGGER trg_work_task_handoffs_no_delete
            BEFORE DELETE ON work_task_handoffs BEGIN
                SELECT RAISE(ABORT, 'read only');
            END;",
        )
        .expect("schema de teste");
        conn
    }

    fn insert_snapshot(conn: &Connection, version: i64, snapshot: &HandoffSnapshot) {
        let raw = serde_json::to_string(snapshot).expect("serializar snapshot");
        let hash = snapshot_sha256(&raw);
        conn.execute(
            "INSERT INTO work_task_handoffs(task_id, version, snapshot_json, snapshot_sha256)
             VALUES(?1, ?2, ?3, ?4)",
            params![snapshot.task.task_id, version, raw, hash],
        )
        .expect("persistir snapshot de teste");
    }

    #[test]
    fn retrieves_exact_version_and_preserves_older_snapshots() {
        let conn = test_connection();
        let first = sample();
        let mut second = sample();
        second.task.status = "running".into();
        second.progress_summary = "Execução iniciada".into();
        insert_snapshot(&conn, 1, &first);
        insert_snapshot(&conn, 2, &second);

        let recovered = get_version_from(&conn, 7, 1)
            .expect("recuperação válida")
            .expect("versão 1 existe");
        assert_eq!(recovered, first);
        assert_eq!(
            get_version_from(&conn, 7, 2)
                .expect("recuperação válida")
                .expect("versão 2 existe"),
            second
        );
        assert!(get_version_from(&conn, 7, 3)
            .expect("versão ausente não é erro")
            .is_none());

        let stored: String = conn
            .query_row(
                "SELECT snapshot_json FROM work_task_handoffs WHERE task_id=7 AND version=1",
                [],
                |row| row.get(0),
            )
            .expect("snapshot original permanece");
        assert_eq!(stored, serde_json::to_string(&first).unwrap());
    }

    #[test]
    fn renders_version_without_mutating_canonical_snapshot() {
        let conn = test_connection();
        let snapshot = sample();
        insert_snapshot(&conn, 1, &snapshot);

        let recovered = get_version_from(&conn, 7, 1)
            .expect("recuperação válida")
            .expect("versão existe");
        let rendered = render_snapshot(&recovered, 7, 1, "messages").expect("projeção válida");
        assert_eq!(rendered["format"], "messages");
        assert_eq!(rendered["content"][0]["role"], "user");
        assert!(rendered["content"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Proprietário: Grifo"));

        let stored: String = conn
            .query_row(
                "SELECT snapshot_json FROM work_task_handoffs WHERE task_id=7 AND version=1",
                [],
                |row| row.get(0),
            )
            .expect("snapshot original permanece");
        assert_eq!(stored, serde_json::to_string(&snapshot).unwrap());
    }

    #[test]
    fn rejects_snapshot_stored_under_another_task_id() {
        let conn = test_connection();
        let snapshot = sample();
        conn.execute(
            "INSERT INTO work_task_handoffs(task_id, version, snapshot_json, snapshot_sha256)
             VALUES(8, 1, ?1, ?2)",
            params![
                serde_json::to_string(&snapshot).unwrap(),
                snapshot_sha256(&serde_json::to_string(&snapshot).unwrap())
            ],
        )
        .expect("persistir snapshot com chave divergente");
        assert!(get_version_from(&conn, 8, 1).is_err());
    }

    #[test]
    fn rejects_corrupted_json_without_mutating_stored_record() {
        let conn = test_connection();
        let corrupted = r#"{"format":"grifo.handoff","schema_version":1,"task":"#;
        conn.execute(
            "INSERT INTO work_task_handoffs(task_id, version, snapshot_json, snapshot_sha256)
             VALUES(7, 1, ?1, ?2)",
            params![corrupted, snapshot_sha256(corrupted)],
        )
        .expect("persistir registro corrompido");

        let error = get_version_from(&conn, 7, 1).expect_err("JSON corrompido deve ser rejeitado");
        assert!(error.contains("Snapshot legado ou inválido"));

        let stored: String = conn
            .query_row(
                "SELECT snapshot_json FROM work_task_handoffs WHERE task_id=7 AND version=1",
                [],
                |row| row.get(0),
            )
            .expect("registro original permanece");
        assert_eq!(stored, corrupted);
    }

    #[test]
    fn prevents_updates_and_deletes_of_versioned_snapshots() {
        let conn = test_connection();
        let snapshot = sample();
        insert_snapshot(&conn, 1, &snapshot);
        assert!(conn
            .execute(
                "UPDATE work_task_handoffs SET snapshot_json='{}' WHERE task_id=7 AND version=1",
                [],
            )
            .is_err());
        assert!(conn
            .execute(
                "DELETE FROM work_task_handoffs WHERE task_id=7 AND version=1",
                [],
            )
            .is_err());
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM work_task_handoffs WHERE task_id=7 AND version=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn detects_snapshot_hash_mismatch_before_deserialization() {
        let conn = test_connection();
        let snapshot = sample();
        insert_snapshot(&conn, 1, &snapshot);
        conn.execute_batch("DROP TRIGGER trg_work_task_handoffs_no_update;")
            .expect("simular remoção externa da proteção no teste");
        conn.execute(
            "UPDATE work_task_handoffs SET snapshot_json=?1 WHERE task_id=7 AND version=1",
            [r#"{"tampered":true}"#],
        )
        .expect("simular alteração externa no teste");
        let error =
            get_version_from(&conn, 7, 1).expect_err("hash divergente deve impedir a leitura");
        assert!(error.contains("SHA-256 divergente"));
    }

    #[test]
    fn reads_legacy_snapshot_with_defaulted_fields_without_rewriting_it() {
        let conn = test_connection();
        let mut legacy = serde_json::to_value(sample()).expect("serializar snapshot");
        let object = legacy.as_object_mut().expect("snapshot é objeto");
        for field in [
            "mission_id",
            "scope",
            "non_goals",
            "acceptance_criteria",
            "required_checks",
            "previous_executor",
            "progress_summary",
            "completed_items",
            "pending_items",
            "blockers",
            "evidence",
            "artifacts",
            "context_refs",
            "decisions",
            "context",
        ] {
            if field == "mission_id" {
                object
                    .get_mut("task")
                    .and_then(Value::as_object_mut)
                    .expect("missão é objeto")
                    .remove(field);
            } else {
                object.remove(field);
            }
        }
        let legacy_json = serde_json::to_string(&legacy).expect("serializar JSON legado");
        conn.execute(
            "INSERT INTO work_task_handoffs(task_id, version, snapshot_json, snapshot_sha256)
             VALUES(7, 1, ?1, ?2)",
            params![legacy_json, snapshot_sha256(&legacy_json)],
        )
        .expect("persistir snapshot legado");

        let recovered = get_version_from(&conn, 7, 1)
            .expect("snapshot legado compatível deve ser lido")
            .expect("versão existe");
        assert_eq!(recovered.task.task_id, 7);
        assert!(recovered.task.scope.is_empty());
        assert!(recovered.completed_items.is_empty());
        assert!(recovered.context.is_none());

        let stored: String = conn
            .query_row(
                "SELECT snapshot_json FROM work_task_handoffs WHERE task_id=7 AND version=1",
                [],
                |row| row.get(0),
            )
            .expect("registro legado permanece");
        assert_eq!(stored, legacy_json);
    }

    #[test]
    fn accepts_valid_grifo_owned_snapshot() {
        assert!(sample().validate().is_ok());
    }

    #[test]
    fn rejects_snapshot_owned_by_executor() {
        let mut snapshot = sample();
        snapshot.task.owner = "qwen".into();
        assert!(snapshot.validate().is_err());
    }

    #[test]
    fn rejects_unknown_schema_version() {
        let mut snapshot = sample();
        snapshot.schema_version += 1;
        assert!(snapshot.validate().is_err());
    }
    #[test]
    fn builds_canonical_snapshot_without_copying_executor_packet() {
        let context = json!({
            "task": {
                "id": 19,
                "goal": "Evoluir o Handoff",
                "mode": "guided",
                "scope": ["src/handoff.rs"],
                "non_goals": ["Não alterar o ciclo de vida"],
                "acceptance_criteria": ["Snapshot independente de modelo"],
                "required_checks": ["cargo test"],
                "status": "running"
            },
            "packet": "Texto legado específico de apresentação",
            "history": [{"from": "prepared", "to": "running"}],
            "continuity": {
                "missions": [{
                    "id": 22,
                    "executor_provider": "openai",
                    "executor_model": "gpt-6"
                }],
                "artifacts": [{
                    "path": "src/main.rs",
                    "operation": "write",
                    "state": "validated",
                    "size_bytes": 2048,
                    "before_sha256": "before",
                    "after_sha256": "after",
                    "validation_status": "passed"
                }],
                "events": [{
                    "id": 4,
                    "tool": "write_file",
                    "status": "success",
                    "summary": "Arquivo atualizado",
                    "created_at": "2026-12-09T12:00:00Z"
                }]
            },
            "project_context": {"files": ["src/handoff.rs"]},
            "historical_context": {"verified": false}
        });

        let snapshot = HandoffSnapshot::from_context(&context, "2026-12-09T12:00:00Z".into())
            .expect("contexto válido deve gerar snapshot");

        assert_eq!(snapshot.task.task_id, 19);
        assert_eq!(snapshot.task.owner, "grifo");
        assert_eq!(snapshot.task.goal, "Evoluir o Handoff");
        assert_eq!(snapshot.artifacts.len(), 1);
        assert_eq!(snapshot.artifacts[0].operation.as_deref(), Some("write"));
        assert_eq!(snapshot.evidence.len(), 1);
        assert_eq!(snapshot.task.mission_id, Some(22));
        assert_eq!(
            snapshot
                .previous_executor
                .as_ref()
                .map(|executor| executor.provider.as_str()),
            Some("openai")
        );
        assert!(snapshot.context.as_ref().unwrap().get("packet").is_none());

        let serialized = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(serialized["format"], HANDOFF_FORMAT);
        assert_eq!(serialized["schema_version"], HANDOFF_SCHEMA_VERSION);
        assert_eq!(
            serialized["context"]["project_context"]["files"][0],
            "src/handoff.rs"
        );
    }

    #[test]
    fn neutral_projections_are_transport_formats_not_executor_prompts() {
        let snapshot = sample();
        let text = snapshot.render_text();
        let messages = json!([{"role":"user","content":text}]);
        assert_eq!(messages[0]["role"], "user");
        assert!(messages[0]["content"]
            .as_str()
            .unwrap()
            .contains("Proprietário: Grifo"));
        let canonical = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(canonical["task"]["owner"], "grifo");
        assert!(canonical.get("system_prompt").is_none());
    }

    #[test]
    fn rejects_malformed_decisions_instead_of_silently_dropping_them() {
        let valid_context = json!({
            "task": {
                "id": 19,
                "goal": "Preservar decisões",
                "mode": "guided",
                "status": "running"
            },
            "decisions": [{
                "decision": "Manter o Handoff independente do executor",
                "rationale": "A missão pertence ao Grifo.",
                "origin": "human",
                "verified": true
            }]
        });
        let snapshot = HandoffSnapshot::from_context(&valid_context, "2026-12-12T00:00:00Z".into())
            .expect("decisão válida deve ser preservada");
        assert_eq!(snapshot.decisions.len(), 1);
        assert_eq!(
            snapshot.decisions[0].decision,
            "Manter o Handoff independente do executor"
        );

        let invalid_context = json!({
            "task": {
                "id": 20,
                "goal": "Não perder decisões",
                "mode": "guided",
                "status": "running"
            },
            "decisions": "formato inválido"
        });
        let error = HandoffSnapshot::from_context(&invalid_context, "2026-12-12T00:00:00Z".into())
            .expect_err("decisões malformadas devem bloquear a criação");
        assert!(error.contains("Decisões do contexto inválidas"));
    }

    #[test]
    fn neutral_text_projection_does_not_claim_an_executor() {
        let text = sample().render_text();
        assert!(text.contains("Proprietário: Grifo"));
        assert!(text.contains("Separar os módulos"));
        assert!(!text.contains("Qwen"));
        assert!(!text.contains("GPT"));
    }
}
