//! Persistência local do histórico operacional de conversas e configurações de provedores.
use rusqlite::{params, Connection};
use serde::Serialize;


#[derive(Serialize)]
pub struct StoredMessage { pub role: String, pub content: String }

fn connect() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::storage::paths::data_file("grifo.sqlite3"))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

pub fn initialize() -> rusqlite::Result<()> {
    std::fs::create_dir_all(crate::storage::paths::data_dir())
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    let conn = connect()?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS chat_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        role TEXT NOT NULL CHECK(role IN ('user','assistant')),
        content TEXT NOT NULL,
        created_at TEXT NOT NULL DEFAULT (datetime('now'))
    );
")?;
    Ok(())
}

pub fn load_history() -> rusqlite::Result<Vec<StoredMessage>> {
    initialize()?;
    let conn = connect()?;
    let mut stmt = conn.prepare("SELECT role, content FROM chat_history ORDER BY id DESC LIMIT 60")?;
    let rows = stmt.query_map([], |row| Ok(StoredMessage { role: row.get(0)?, content: row.get(1)? }))?;
    let mut messages = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    messages.reverse();
    Ok(messages)
}

pub fn replace_history(messages: &[(String, String)]) -> rusqlite::Result<()> {
    initialize()?;
    let mut conn = connect()?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM chat_history", [])?;
    for (role, content) in messages.iter().rev().take(60).collect::<Vec<_>>().into_iter().rev() {
        tx.execute("INSERT INTO chat_history(role, content) VALUES (?1, ?2)", params![role, content])?;
    }
    tx.commit()
}

