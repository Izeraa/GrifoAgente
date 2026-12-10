//! Persistência exclusiva das conexões e referências de configuração dos provedores de IA.
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::PathBuf;

const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE provider_connections (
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
CREATE INDEX idx_provider_connections_enabled ON provider_connections(enabled, priority DESC);
";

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

fn db_path() -> PathBuf {
    crate::storage::paths::data_file(crate::storage::paths::DB_PROVIDERS)
}

/// Cria providers.sqlite3 vazio. Não copia conexões nem referências do grifo.sqlite3 antigo.
pub fn initialize() -> Result<(), String> {
    let path = db_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let conn = Connection::open(&path).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version == SCHEMA_VERSION {
        return validate_schema(&conn);
    }
    if version != 0 {
        return Err(format!("providers.sqlite3 possui user_version={version}; esperado {SCHEMA_VERSION}. Nenhuma alteração foi feita."));
    }
    let objects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
        [], |row| row.get(0)
    ).map_err(|e| e.to_string())?;
    if objects != 0 {
        return Err("providers.sqlite3 já contém objetos sem versão reconhecida. O banco foi preservado sem alterações.".into());
    }
    conn.execute_batch(&format!(
        "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
    ))
    .map_err(|e| e.to_string())?;
    validate_schema(&conn)
}

fn validate_schema(conn: &Connection) -> Result<(), String> {
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='provider_connections'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists != 1 {
        return Err(
            "Schema providers.sqlite3 inválido: tabela provider_connections ausente.".into(),
        );
    }
    Ok(())
}

fn connect() -> rusqlite::Result<Connection> {
    initialize().map_err(|error| {
        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(error)))
    })?;
    let conn = Connection::open(db_path())?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

pub fn list_provider_connections() -> rusqlite::Result<Vec<ProviderConnectionRecord>> {
    let conn = connect()?;
    let mut stmt = conn.prepare(
        "SELECT id, name, provider, kind, base_url, model, access_tier, enabled, priority, secret_ref
         FROM provider_connections ORDER BY priority DESC, id ASC"
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(ProviderConnectionRecord {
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
        })
    })?;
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
    let conn = connect()?;
    if let Some(id) = id {
        let changed = conn.execute(
            "UPDATE provider_connections SET name=?1, provider=?2, kind=?3, base_url=?4,
             model=?5, access_tier=?6, enabled=?7, priority=?8, secret_ref=?9,
             updated_at=datetime('now') WHERE id=?10",
            params![
                name,
                provider,
                kind,
                base_url,
                model,
                access_tier,
                enabled as i64,
                priority,
                secret_ref,
                id
            ],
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
    let conn = connect()?;
    Ok(conn.execute("DELETE FROM provider_connections WHERE id=?1", [id])? > 0)
}

pub fn set_provider_secret_ref(id: i64, secret_ref: &str) -> rusqlite::Result<()> {
    let conn = connect()?;
    let changed = conn.execute(
        "UPDATE provider_connections SET secret_ref=?1, updated_at=datetime('now') WHERE id=?2",
        params![secret_ref, id],
    )?;
    if changed == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_versioned_provider_database_and_roundtrips_connection() {
        let _dir = crate::storage::paths::TestDataDir::new("providers-schema");
        initialize().unwrap();
        let conn = Connection::open(db_path()).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(conn);
        let id = save_provider_connection(
            None,
            "Local",
            "llamafile",
            "local",
            "http://127.0.0.1:8080",
            "model",
            "unknown",
            true,
            1,
            "secret:local",
        )
        .unwrap();
        let rows = list_provider_connections().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id);
        assert_eq!(rows[0].secret_ref, "secret:local");
        assert!(delete_provider_connection(id).unwrap());
        let conn = Connection::open(db_path()).unwrap();
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn refuses_unknown_nonempty_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("providers-unknown");
        let conn = Connection::open(db_path()).unwrap();
        conn.execute_batch("CREATE TABLE preserve_me(value TEXT NOT NULL); INSERT INTO preserve_me VALUES('keep');").unwrap();
        drop(conn);
        assert!(initialize().is_err());
        let conn = Connection::open(db_path()).unwrap();
        let value: String = conn
            .query_row("SELECT value FROM preserve_me", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "keep");
    }
}
