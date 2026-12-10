//! Persistência exclusiva do histórico operacional de conversas.
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Serialize)]
pub struct StoredMessage {
    pub role: String,
    pub content: String,
}

const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE chat_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    role TEXT NOT NULL CHECK(role IN ('user','assistant')),
    content TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
";

fn open_connection() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::storage::paths::data_file(
        crate::storage::paths::DB_MEMORY,
    ))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

fn validate_schema(conn: &Connection) -> rusqlite::Result<()> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='chat_history'",
        [],
        |row| row.get(0),
    )?;
    if exists != 1 {
        return Err(rusqlite::Error::InvalidQuery);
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

pub fn load_history() -> rusqlite::Result<Vec<StoredMessage>> {
    initialize()?;
    let conn = connect()?;
    let mut stmt =
        conn.prepare("SELECT role, content FROM chat_history ORDER BY id DESC LIMIT 60")?;
    let rows = stmt.query_map([], |row| {
        Ok(StoredMessage {
            role: row.get(0)?,
            content: row.get(1)?,
        })
    })?;
    let mut messages = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    messages.reverse();
    Ok(messages)
}

pub fn replace_history(messages: &[(String, String)]) -> rusqlite::Result<()> {
    initialize()?;
    let mut conn = connect()?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM chat_history", [])?;
    for (role, content) in messages
        .iter()
        .rev()
        .take(60)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        tx.execute(
            "INSERT INTO chat_history(role, content) VALUES (?1, ?2)",
            params![role, content],
        )?;
    }
    tx.commit()
}

#[cfg(test)]
mod database_tests {
    use super::*;

    #[test]
    fn creates_versioned_memory_database_and_roundtrips_chat_history() {
        let _dir = crate::storage::paths::TestDataDir::new("memory-schema");
        initialize().unwrap();
        let conn = open_connection().unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(conn);
        replace_history(&[
            ("user".into(), "hello".into()),
            ("assistant".into(), "world".into()),
        ])
        .unwrap();
        let messages = load_history().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].content, "hello");
        let conn = open_connection().unwrap();
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn refuses_unknown_nonempty_memory_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("memory-unknown");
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
