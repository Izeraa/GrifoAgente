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
    CREATE TABLE IF NOT EXISTS provider_connections (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        provider TEXT NOT NULL,
        kind TEXT NOT NULL CHECK(kind IN ('direct','aggregator','local')),
        base_url TEXT NOT NULL,
        model TEXT NOT NULL DEFAULT '',
        access_tier TEXT NOT NULL CHECK(access_tier IN ('free','paid','unknown')),
        enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
        priority INTEGER NOT NULL DEFAULT 0,
        secret_ref TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL DEFAULT (datetime('now')),
        updated_at TEXT NOT NULL DEFAULT (datetime('now'))
    );
    CREATE INDEX IF NOT EXISTS idx_provider_connections_enabled ON provider_connections(enabled, priority DESC);")?;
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

#[derive(Clone, Debug, Serialize)]
pub struct ProviderConnectionRecord {
    pub id: i64,
    pub name: String,
    pub provider: String,
    pub kind: String,
    pub base_url: String,
    pub model: String,
    pub access_tier: String,
    pub enabled: bool,
    pub priority: i32,
    pub secret_ref: String,
}

pub fn list_provider_connections() -> rusqlite::Result<Vec<ProviderConnectionRecord>> {
    initialize()?;
    let conn = connect()?;
    let mut stmt = conn.prepare(
        "SELECT id, name, provider, kind, base_url, model, access_tier, enabled, priority, secret_ref
         FROM provider_connections ORDER BY priority DESC, id ASC"
    )?;
    let rows = stmt.query_map([], |row| Ok(ProviderConnectionRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        provider: row.get(2)?,
        kind: row.get(3)?,
        base_url: row.get(4)?,
        model: row.get(5)?,
        access_tier: row.get(6)?,
        enabled: row.get::<_, i64>(7)? != 0,
        priority: row.get(8)?,
        secret_ref: row.get(9)?,
    }))?;
    rows.collect()
}

pub fn save_provider_connection(
    id: Option<i64>,
    name: &str,
    provider: &str,
    kind: &str,
    base_url: &str,
    model: &str,
    access_tier: &str,
    enabled: bool,
    priority: i32,
    secret_ref: &str,
) -> rusqlite::Result<i64> {
    initialize()?;
    let conn = connect()?;
    if let Some(id) = id {
        let changed = conn.execute(
            "UPDATE provider_connections SET name=?1, provider=?2, kind=?3, base_url=?4,
             model=?5, access_tier=?6, enabled=?7, priority=?8, secret_ref=?9,
             updated_at=datetime('now') WHERE id=?10",
            params![name, provider, kind, base_url, model, access_tier, enabled as i64, priority, secret_ref, id],
        )?;
        if changed == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(id)
    } else {
        conn.execute(
            "INSERT INTO provider_connections(name, provider, kind, base_url, model, access_tier, enabled, priority, secret_ref)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![name, provider, kind, base_url, model, access_tier, enabled as i64, priority, secret_ref],
        )?;
        Ok(conn.last_insert_rowid())
    }
}

pub fn delete_provider_connection(id: i64) -> rusqlite::Result<bool> {
    initialize()?;
    let conn = connect()?;
    Ok(conn.execute("DELETE FROM provider_connections WHERE id=?1", [id])? > 0)
}

pub fn set_provider_secret_ref(id: i64, secret_ref: &str) -> rusqlite::Result<()> {
    initialize()?;
    let conn = connect()?;
    let changed = conn.execute(
        "UPDATE provider_connections SET secret_ref=?1, updated_at=datetime('now') WHERE id=?2",
        params![secret_ref, id],
    )?;
    if changed == 0 { return Err(rusqlite::Error::QueryReturnedNoRows); }
    Ok(())
}
