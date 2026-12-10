//! Seleção global de modelos: uma IA principal e alternativas opcionais.
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Selection {
    pub primary_id: Option<i64>,
    #[serde(default)]
    pub alternative_ids: Vec<i64>,
}

fn db() -> rusqlite::Result<Connection> {
    let conn = Connection::open(crate::storage::paths::data_file("grifo.sqlite3"))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS orchestration_settings (
            id INTEGER PRIMARY KEY CHECK(id=1),
            primary_connection_id INTEGER,
            alternative_connection_ids TEXT NOT NULL DEFAULT '[]',
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        INSERT OR IGNORE INTO orchestration_settings(id, primary_connection_id, alternative_connection_ids)
        VALUES (1, NULL, '[]');")?;
    Ok(conn)
}

pub fn load() -> rusqlite::Result<Selection> {
    let conn = db()?;
    let (primary_id, alternatives): (Option<i64>, String) = conn.query_row(
        "SELECT primary_connection_id, alternative_connection_ids FROM orchestration_settings WHERE id=1",
        [], |row| Ok((row.get(0)?, row.get(1)?))
    )?;
    let alternative_ids = serde_json::from_str::<Vec<i64>>(&alternatives).unwrap_or_default();
    Ok(Selection {
        primary_id,
        alternative_ids,
    })
}

pub fn save(selection: &Selection) -> rusqlite::Result<()> {
    let mut conn = db()?;
    let tx = conn.transaction()?;
    let mut unique = Vec::new();
    for id in &selection.alternative_ids {
        if Some(*id) != selection.primary_id && !unique.contains(id) {
            unique.push(*id);
        }
    }
    let alternatives = serde_json::to_string(&unique)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    tx.execute(
        "INSERT INTO orchestration_settings(id, primary_connection_id, alternative_connection_ids, updated_at)
         VALUES (1, ?1, ?2, datetime('now'))
         ON CONFLICT(id) DO UPDATE SET primary_connection_id=excluded.primary_connection_id,
         alternative_connection_ids=excluded.alternative_connection_ids, updated_at=datetime('now')",
        params![selection.primary_id, alternatives],
    )?;
    tx.commit()
}
