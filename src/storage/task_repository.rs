//! Repositório SQLite das tarefas e evidências de execução.
use crate::core::task::{TaskClass, TaskSnapshot, TaskStatus};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct StoredTask {
    pub snapshot: TaskSnapshot,
    pub payload: Value,
}

const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    class TEXT NOT NULL CHECK(class IN ('io','cpu','network')),
    status TEXT NOT NULL CHECK(status IN ('queued','running','succeeded','failed')),
    submitted_at INTEGER NOT NULL,
    started_at INTEGER,
    finished_at INTEGER,
    payload_json TEXT NOT NULL,
    result_json TEXT,
    error TEXT
);
CREATE INDEX idx_tasks_status_id ON tasks(status, id);
CREATE TABLE task_evidence (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id INTEGER NOT NULL,
    evidence_type TEXT NOT NULL,
    content_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(task_id, evidence_type),
    FOREIGN KEY(task_id) REFERENCES tasks(id) ON DELETE CASCADE
);
CREATE INDEX idx_task_evidence_task ON task_evidence(task_id);
";

fn database_path() -> PathBuf {
    crate::storage::paths::data_file(crate::storage::paths::DB_TASKS)
}

fn open_connection() -> rusqlite::Result<Connection> {
    let conn = Connection::open(database_path())?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

fn validate_schema(conn: &Connection) -> rusqlite::Result<()> {
    for table in ["tasks", "task_evidence"] {
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [table],
            |row| row.get(0),
        )?;
        if exists != 1 {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    Ok(())
}

pub fn initialize() -> rusqlite::Result<()> {
    std::fs::create_dir_all(crate::storage::paths::data_dir())
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    let conn = open_connection()?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == SCHEMA_VERSION {
        validate_schema(&conn)?;
    } else {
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
        validate_schema(&conn)?;
    }
    conn.execute_batch("PRAGMA journal_mode=WAL;")?;
    Ok(())
}

fn connect() -> rusqlite::Result<Connection> {
    initialize()?;
    open_connection()
}

fn class_name(class: TaskClass) -> &'static str {
    match class {
        TaskClass::Io => "io",
        TaskClass::Cpu => "cpu",
        TaskClass::Network => "network",
    }
}

fn parse_class(value: &str) -> rusqlite::Result<TaskClass> {
    match value {
        "io" => Ok(TaskClass::Io),
        "cpu" => Ok(TaskClass::Cpu),
        "network" => Ok(TaskClass::Network),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

fn status_name(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Queued => "queued",
        TaskStatus::Running => "running",
        TaskStatus::Succeeded => "succeeded",
        TaskStatus::Failed => "failed",
    }
}

fn parse_status(value: &str) -> rusqlite::Result<TaskStatus> {
    match value {
        "queued" => Ok(TaskStatus::Queued),
        "running" => Ok(TaskStatus::Running),
        "succeeded" => Ok(TaskStatus::Succeeded),
        "failed" => Ok(TaskStatus::Failed),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

pub fn create_task(
    kind: &str,
    class: TaskClass,
    submitted_at: u64,
    payload: &Value,
) -> rusqlite::Result<TaskSnapshot> {
    let conn = connect()?;
    let payload_json = serde_json::to_string(payload)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    conn.execute(
        "INSERT INTO tasks(kind,class,status,submitted_at,payload_json)
         VALUES (?1,?2,'queued',?3,?4)",
        params![kind, class_name(class), submitted_at as i64, payload_json],
    )?;
    Ok(TaskSnapshot {
        id: conn.last_insert_rowid() as u64,
        kind: kind.to_string(),
        class,
        status: TaskStatus::Queued,
        submitted_at,
        started_at: None,
        finished_at: None,
        result: None,
        error: None,
    })
}

pub fn update_task(snapshot: &TaskSnapshot) -> rusqlite::Result<()> {
    let mut conn = connect()?;
    let tx = conn.transaction()?;
    let result_json = snapshot
        .result
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    let changed = tx.execute(
        "UPDATE tasks SET status=?1, started_at=?2, finished_at=?3, result_json=?4, error=?5
         WHERE id=?6",
        params![
            status_name(&snapshot.status),
            snapshot.started_at.map(|value| value as i64),
            snapshot.finished_at.map(|value| value as i64),
            result_json,
            snapshot.error,
            snapshot.id as i64
        ],
    )?;
    if changed == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }

    if let Some(result) = &snapshot.result {
        let content = serde_json::to_string(result)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        tx.execute(
            "INSERT INTO task_evidence(task_id,evidence_type,content_json)
             VALUES (?1,'result',?2)
             ON CONFLICT(task_id,evidence_type) DO UPDATE SET content_json=excluded.content_json",
            params![snapshot.id as i64, content],
        )?;
    }
    if let Some(error) = &snapshot.error {
        let content = serde_json::to_string(&serde_json::json!({"error":error}))
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        tx.execute(
            "INSERT INTO task_evidence(task_id,evidence_type,content_json)
             VALUES (?1,'error',?2)
             ON CONFLICT(task_id,evidence_type) DO UPDATE SET content_json=excluded.content_json",
            params![snapshot.id as i64, content],
        )?;
    }
    tx.commit()
}

pub fn load_recent(limit: usize) -> rusqlite::Result<Vec<StoredTask>> {
    let conn = connect()?;
    let mut statement = conn.prepare(
        "SELECT id,kind,class,status,submitted_at,started_at,finished_at,
                payload_json,result_json,error
         FROM tasks ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = statement.query_map([limit.clamp(1, 1000) as i64], |row| {
        let class: String = row.get(2)?;
        let status: String = row.get(3)?;
        let payload_json: String = row.get(7)?;
        let result_json: Option<String> = row.get(8)?;
        let result = result_json
            .map(|value| serde_json::from_str(&value))
            .transpose()
            .map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    8,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
        let payload = serde_json::from_str(&payload_json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                7,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
        Ok(StoredTask {
            snapshot: TaskSnapshot {
                id: row.get::<_, i64>(0)? as u64,
                kind: row.get(1)?,
                class: parse_class(&class)?,
                status: parse_status(&status)?,
                submitted_at: row.get::<_, i64>(4)? as u64,
                started_at: row.get::<_, Option<i64>>(5)?.map(|value| value as u64),
                finished_at: row.get::<_, Option<i64>>(6)?.map(|value| value as u64),
                result,
                error: row.get(9)?,
            },
            payload,
        })
    })?;
    let mut tasks = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    tasks.reverse();
    Ok(tasks)
}

pub fn get_task(id: u64) -> rusqlite::Result<Option<TaskSnapshot>> {
    let conn = connect()?;
    let row = conn
        .query_row(
            "SELECT id,kind,class,status,submitted_at,started_at,finished_at,result_json,error
         FROM tasks WHERE id=?1",
            [id as i64],
            |row| {
                let class: String = row.get(2)?;
                let status: String = row.get(3)?;
                let result_json: Option<String> = row.get(7)?;
                let result = result_json
                    .map(|value| serde_json::from_str(&value))
                    .transpose()
                    .map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            7,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })?;
                Ok(TaskSnapshot {
                    id: row.get::<_, i64>(0)? as u64,
                    kind: row.get(1)?,
                    class: parse_class(&class)?,
                    status: parse_status(&status)?,
                    submitted_at: row.get::<_, i64>(4)? as u64,
                    started_at: row.get::<_, Option<i64>>(5)?.map(|value| value as u64),
                    finished_at: row.get::<_, Option<i64>>(6)?.map(|value| value as u64),
                    result,
                    error: row.get(8)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

#[cfg(test)]
mod database_tests {
    use super::*;

    #[test]
    fn creates_versioned_scheduler_database_and_persists_task() {
        let _dir = crate::storage::paths::TestDataDir::new("scheduler-schema");
        initialize().unwrap();
        let conn = open_connection().unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(conn);
        let task = create_task(
            "unit-test",
            TaskClass::Io,
            10,
            &serde_json::json!({"ok":true}),
        )
        .unwrap();
        assert!(task.id > 0);
        let loaded = get_task(task.id).unwrap().unwrap();
        assert_eq!(loaded.kind, "unit-test");
        let conn = open_connection().unwrap();
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn refuses_unknown_nonempty_scheduler_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("scheduler-unknown");
        let conn = open_connection().unwrap();
        conn.execute_batch("CREATE TABLE preserve_me(value TEXT NOT NULL); INSERT INTO preserve_me VALUES('keep');").unwrap();
        drop(conn);
        assert!(initialize().is_err());
        let conn = open_connection().unwrap();
        let value: String = conn
            .query_row("SELECT value FROM preserve_me", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "keep");
    }
}
