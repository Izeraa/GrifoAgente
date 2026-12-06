//! Persistência local do histórico do Grifo e da memória relacional Git.
use rusqlite::{params, Connection};
use serde::Serialize;


#[derive(Serialize)]
pub struct StoredMessage { pub role: String, pub content: String }

#[derive(Clone, Debug)]
pub struct GitCommitRecord {
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub authored_at: String,
    pub subject: String,
    pub files: Vec<String>,
}

#[derive(Serialize)]
pub struct StoredGitCommit {
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub authored_at: String,
    pub subject: String,
    pub files: Vec<String>,
}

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
    CREATE TABLE IF NOT EXISTS git_repositories (
        id TEXT PRIMARY KEY,
        root_path TEXT NOT NULL UNIQUE,
        branch TEXT NOT NULL,
        head_hash TEXT NOT NULL,
        last_synced_at TEXT NOT NULL DEFAULT (datetime('now'))
    );
    CREATE TABLE IF NOT EXISTS git_commits (
        repo_id TEXT NOT NULL,
        hash TEXT NOT NULL,
        short_hash TEXT NOT NULL,
        author TEXT NOT NULL,
        authored_at TEXT NOT NULL,
        subject TEXT NOT NULL,
        PRIMARY KEY(repo_id, hash),
        FOREIGN KEY(repo_id) REFERENCES git_repositories(id) ON DELETE CASCADE
    );
    CREATE TABLE IF NOT EXISTS git_commit_files (
        repo_id TEXT NOT NULL,
        commit_hash TEXT NOT NULL,
        path TEXT NOT NULL,
        PRIMARY KEY(repo_id, commit_hash, path),
        FOREIGN KEY(repo_id, commit_hash) REFERENCES git_commits(repo_id, hash) ON DELETE CASCADE
    );
    CREATE INDEX IF NOT EXISTS idx_git_commits_date ON git_commits(repo_id, authored_at DESC);
    CREATE INDEX IF NOT EXISTS idx_git_commit_files_path ON git_commit_files(repo_id, path);
    CREATE INDEX IF NOT EXISTS idx_git_commits_subject ON git_commits(repo_id, subject);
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

/// Persiste metadados e arquivos alterados por commit, sem copiar conteúdo dos arquivos.
pub fn store_git_history(
    root_path: &str,
    branch: &str,
    head_hash: &str,
    commits: &[GitCommitRecord],
) -> rusqlite::Result<usize> {
    use sha2::{Digest, Sha256};
    initialize()?;
    let repo_id = Sha256::digest(root_path.as_bytes())
        .iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let mut conn = connect()?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO git_repositories(id, root_path, branch, head_hash, last_synced_at)
         VALUES (?1, ?2, ?3, ?4, datetime('now'))
         ON CONFLICT(id) DO UPDATE SET root_path=excluded.root_path, branch=excluded.branch,
         head_hash=excluded.head_hash, last_synced_at=datetime('now')",
        params![repo_id, root_path, branch, head_hash],
    )?;
    for commit in commits {
        tx.execute(
            "INSERT INTO git_commits(repo_id, hash, short_hash, author, authored_at, subject)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(repo_id, hash) DO UPDATE SET short_hash=excluded.short_hash,
             author=excluded.author, authored_at=excluded.authored_at, subject=excluded.subject",
            params![repo_id, commit.hash, commit.short_hash, commit.author, commit.authored_at, commit.subject],
        )?;
        tx.execute("DELETE FROM git_commit_files WHERE repo_id=?1 AND commit_hash=?2", params![repo_id, commit.hash])?;
        for path in &commit.files {
            tx.execute(
                "INSERT OR IGNORE INTO git_commit_files(repo_id, commit_hash, path) VALUES (?1, ?2, ?3)",
                params![repo_id, commit.hash, path],
            )?;
        }
    }
    tx.commit()?;
    Ok(commits.len())
}

/// Pesquisa commits por assunto, autor ou caminho de arquivo; query vazia lista os recentes.
pub fn search_git_history(root_path: &str, query: &str, limit: usize) -> rusqlite::Result<Vec<StoredGitCommit>> {
    use sha2::{Digest, Sha256};
    initialize()?;
    let conn = connect()?;
    let repo_id = Sha256::digest(root_path.as_bytes())
        .iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let pattern = format!("%{}%", query.trim());
    let mut stmt = conn.prepare(
        "SELECT c.hash, c.short_hash, c.author, c.authored_at, c.subject
         FROM git_commits c
         WHERE c.repo_id=?1 AND (?2='' OR c.subject LIKE ?3 OR c.author LIKE ?3 OR
               EXISTS (SELECT 1 FROM git_commit_files x WHERE x.repo_id=c.repo_id AND x.commit_hash=c.hash AND x.path LIKE ?3))
         ORDER BY c.authored_at DESC LIMIT ?4"
    )?;
    let rows = stmt.query_map(
        params![repo_id, query.trim(), pattern, limit.clamp(1, 100) as i64],
        |row| Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
        )),
    )?;
    let records = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);

    let mut results = Vec::with_capacity(records.len());
    for (hash, short_hash, author, authored_at, subject) in records {
        let mut file_stmt = conn.prepare(
            "SELECT path FROM git_commit_files WHERE repo_id=?1 AND commit_hash=?2 ORDER BY path"
        )?;
        let file_rows = file_stmt.query_map(params![repo_id, hash], |row| row.get::<_, String>(0))?;
        let files = file_rows.collect::<rusqlite::Result<Vec<_>>>()?;
        results.push(StoredGitCommit { hash, short_hash, author, authored_at, subject, files });
    }
    Ok(results)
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
