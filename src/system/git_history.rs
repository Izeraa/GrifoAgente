//! Persistência exclusiva do histórico Git indexado por workspace.
use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE git_repositories (
    id TEXT PRIMARY KEY,
    root_path TEXT NOT NULL UNIQUE,
    branch TEXT NOT NULL,
    head_hash TEXT NOT NULL,
    last_synced_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE git_commits (
    repo_id TEXT NOT NULL,
    hash TEXT NOT NULL,
    short_hash TEXT NOT NULL,
    author TEXT NOT NULL,
    authored_at TEXT NOT NULL,
    subject TEXT NOT NULL,
    PRIMARY KEY(repo_id, hash),
    FOREIGN KEY(repo_id) REFERENCES git_repositories(id) ON DELETE CASCADE
);
CREATE TABLE git_commit_files (
    repo_id TEXT NOT NULL,
    commit_hash TEXT NOT NULL,
    path TEXT NOT NULL,
    PRIMARY KEY(repo_id, commit_hash, path),
    FOREIGN KEY(repo_id, commit_hash) REFERENCES git_commits(repo_id, hash) ON DELETE CASCADE
);
CREATE INDEX idx_git_commits_date ON git_commits(repo_id, authored_at DESC);
CREATE INDEX idx_git_commit_files_path ON git_commit_files(repo_id, path);
CREATE INDEX idx_git_commits_subject ON git_commits(repo_id, subject);
";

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

#[derive(Clone, Debug)]
pub struct GitFileChange {
    pub hash: String,
    pub short_hash: String,
    pub authored_at: String,
    pub subject: String,
    pub path: String,
}

fn db_path() -> PathBuf {
    crate::storage::paths::data_file(crate::storage::paths::DB_GIT)
}

pub fn repository_id(root_path: &str) -> String {
    Sha256::digest(root_path.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Cria apenas git.sqlite3 vazio. Não importa tabelas nem registros do banco central antigo.
pub fn initialize() -> Result<(), String> {
    let path = db_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let conn = Connection::open(&path).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(|e| e.to_string())?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version == SCHEMA_VERSION {
        return validate_schema(&conn);
    }
    if version != 0 {
        return Err(format!("git.sqlite3 possui user_version={version}; esperado {SCHEMA_VERSION}. Nenhuma alteração foi feita."));
    }
    let objects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
        [], |row| row.get(0)
    ).map_err(|e| e.to_string())?;
    if objects != 0 {
        return Err("git.sqlite3 já contém objetos sem versão reconhecida. O banco foi preservado sem alterações.".into());
    }
    conn.execute_batch(&format!(
        "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
    ))
    .map_err(|e| e.to_string())?;
    validate_schema(&conn)
}

fn validate_schema(conn: &Connection) -> Result<(), String> {
    for table in ["git_repositories", "git_commits", "git_commit_files"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists != 1 {
            return Err(format!(
                "Schema git.sqlite3 inválido: tabela {table} ausente."
            ));
        }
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

pub fn store_git_history(
    root_path: &str,
    branch: &str,
    head_hash: &str,
    commits: &[GitCommitRecord],
) -> rusqlite::Result<usize> {
    let repo_id = repository_id(root_path);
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
            params![
                repo_id,
                commit.hash,
                commit.short_hash,
                commit.author,
                commit.authored_at,
                commit.subject
            ],
        )?;
        tx.execute(
            "DELETE FROM git_commit_files WHERE repo_id=?1 AND commit_hash=?2",
            params![repo_id, commit.hash],
        )?;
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

pub fn search_git_history(
    root_path: &str,
    query: &str,
    limit: usize,
) -> rusqlite::Result<Vec<StoredGitCommit>> {
    let conn = connect()?;
    let repo_id = repository_id(root_path);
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
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        },
    )?;
    let records = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);
    let mut results = Vec::with_capacity(records.len());
    for (hash, short_hash, author, authored_at, subject) in records {
        let mut file_stmt = conn.prepare(
            "SELECT path FROM git_commit_files WHERE repo_id=?1 AND commit_hash=?2 ORDER BY path",
        )?;
        let file_rows =
            file_stmt.query_map(params![repo_id, hash], |row| row.get::<_, String>(0))?;
        let files = file_rows.collect::<rusqlite::Result<Vec<_>>>()?;
        results.push(StoredGitCommit {
            hash,
            short_hash,
            author,
            authored_at,
            subject,
            files,
        });
    }
    Ok(results)
}

pub fn search_changed_files(
    root_path: &str,
    query: &str,
    limit: usize,
) -> rusqlite::Result<Vec<GitFileChange>> {
    let conn = connect()?;
    let repo_id = repository_id(root_path);
    let pattern = format!("%{}%", query.trim());
    let mut stmt = conn.prepare(
        "SELECT c.hash,c.short_hash,c.authored_at,c.subject,f.path
         FROM git_commits c JOIN git_commit_files f
           ON f.repo_id=c.repo_id AND f.commit_hash=c.hash
         WHERE c.repo_id=?1 AND (?2='' OR c.subject LIKE ?3 OR f.path LIKE ?3)
         ORDER BY c.authored_at DESC LIMIT ?4",
    )?;
    let rows = stmt.query_map(
        params![repo_id, query.trim(), pattern, limit.clamp(1, 300) as i64],
        |row| {
            Ok(GitFileChange {
                hash: row.get(0)?,
                short_hash: row.get(1)?,
                authored_at: row.get(2)?,
                subject: row.get(3)?,
                path: row.get(4)?,
            })
        },
    )?;
    rows.collect()
}

/// Snapshot paginado do histórico já persistido, sem inicializar nem modificar o SQLite.
///
/// O workspace deve existir e é resolvido para caminho canônico, igual ao usado
/// por git.rs durante a sincronização. O banco precisa existir e ter schema conhecido.
pub fn knowledge_snapshot(
    workspace: &str,
    offset: usize,
    limit: usize,
) -> Result<serde_json::Value, String> {
    use rusqlite::OpenFlags;
    use serde_json::json;

    let root = std::path::Path::new(workspace)
        .canonicalize()
        .map_err(|error| format!("Workspace Git indisponível: {error}"))?;
    if !root.is_dir() {
        return Err("O workspace do histórico Git não é um diretório.".into());
    }
    let root_text = root.to_string_lossy().into_owned();
    let repo_id = repository_id(&root_text);

    let data_dir = crate::storage::paths::data_dir()
        .canonicalize()
        .map_err(|error| format!("Diretório de dados indisponível: {error}"))?;
    let expected_path = data_dir.join(crate::storage::paths::DB_GIT);
    let canonical_db = expected_path
        .canonicalize()
        .map_err(|error| format!("Banco git.sqlite3 indisponível: {error}"))?;
    if !canonical_db.starts_with(&data_dir) || !canonical_db.is_file() {
        return Err(
            "O banco Git não é um arquivo regular dentro do diretório de dados autorizado.".into(),
        );
    }

    let conn = Connection::open_with_flags(
        canonical_db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("Não foi possível abrir git.sqlite3 somente para leitura: {error}"))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| error.to_string())?;

    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| {
            format!("Não foi possível verificar a versão do histórico Git: {error}")
        })?;
    if version != SCHEMA_VERSION {
        return Err(format!(
            "git.sqlite3 possui user_version={version}; esperado {SCHEMA_VERSION}. O OctopusHAT não tentará inicializar ou migrar o banco."
        ));
    }
    validate_schema(&conn)?;

    let repository_exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM git_repositories WHERE id=?1 AND root_path=?2",
            params![repo_id, root_text],
            |row| row.get(0),
        )
        .map_err(|error| {
            format!("Não foi possível validar o repositório no histórico Git: {error}")
        })?;
    if repository_exists == 0 {
        return Err("O workspace ainda não possui histórico Git sincronizado.".into());
    }

    let page_limit = limit.clamp(1, 32);
    let query_limit = page_limit.saturating_add(1);
    let mut stmt = conn
        .prepare(
            "SELECT hash, short_hash, author, authored_at, subject
         FROM git_commits WHERE repo_id=?1
         ORDER BY authored_at DESC, hash DESC LIMIT ?2 OFFSET ?3",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(
            params![
                repo_id,
                query_limit as i64,
                offset.min(i64::MAX as usize) as i64
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .map_err(|error| error.to_string())?;
    let mut records = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;
    drop(stmt);

    let has_more = records.len() > page_limit;
    if has_more {
        records.truncate(page_limit);
    }

    let mut commits = Vec::with_capacity(records.len());
    for (hash, short_hash, author, authored_at, subject) in records {
        let mut file_stmt = conn.prepare(
            "SELECT path FROM git_commit_files WHERE repo_id=?1 AND commit_hash=?2 ORDER BY path"
        ).map_err(|error| error.to_string())?;
        let file_rows = file_stmt
            .query_map(params![repo_id, hash], |row| row.get::<_, String>(0))
            .map_err(|error| error.to_string())?;
        let files = file_rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?;
        commits.push(json!({
            "hash": hash,
            "short_hash": short_hash,
            "author": author,
            "authored_at": authored_at,
            "subject": subject,
            "files": files
        }));
    }

    Ok(json!({
        "workspace": root_text,
        "repo_id": repo_id,
        "offset": offset,
        "limit": page_limit,
        "commits": commits,
        "has_more": has_more
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_versioned_git_database_and_roundtrips_history() {
        let _dir = crate::storage::paths::TestDataDir::new("git-schema");
        initialize().unwrap();
        let conn = Connection::open(db_path()).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(conn);
        let repo = "/workspace/demo";
        let record = GitCommitRecord {
            hash: "abc123".into(),
            short_hash: "abc123".into(),
            author: "author".into(),
            authored_at: "2026-01-01T00:00:00Z".into(),
            subject: "initial".into(),
            files: vec!["src/lib.rs".into()],
        };
        store_git_history(repo, "main", "abc123", &[record]).unwrap();
        let found = search_git_history(repo, "initial", 10).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].files, vec!["src/lib.rs"]);
        let changes = search_changed_files(repo, "", 10).unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].path, "src/lib.rs");
        let conn = Connection::open(db_path()).unwrap();
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn refuses_unknown_nonempty_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("git-unknown");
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

    #[test]
    fn knowledge_snapshot_is_read_only_and_does_not_initialize_missing_database() {
        let guard = crate::storage::paths::TestDataDir::new("git-knowledge-snapshot");
        let workspace = guard.path().join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        let workspace_text = workspace
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let record = GitCommitRecord {
            hash: "abc123".into(),
            short_hash: "abc123".into(),
            author: "author".into(),
            authored_at: "2026-01-01T00:00:00Z".into(),
            subject: "snapshot test".into(),
            files: vec!["src/lib.rs".into()],
        };
        store_git_history(&workspace_text, "main", "abc123", &[record]).unwrap();

        let database = crate::storage::paths::data_file(crate::storage::paths::DB_GIT);
        let before = std::fs::read(&database).unwrap();
        let snapshot = knowledge_snapshot(&workspace_text, 0, 16).unwrap();
        let after = std::fs::read(&database).unwrap();
        assert_eq!(before, after);
        assert_eq!(snapshot["commits"][0]["subject"], "snapshot test");
        assert_eq!(snapshot["commits"][0]["files"][0], "src/lib.rs");
        assert_eq!(snapshot["has_more"], false);

        let missing_guard = crate::storage::paths::TestDataDir::new("git-knowledge-missing");
        let missing_workspace = missing_guard.path().join("workspace");
        std::fs::create_dir_all(&missing_workspace).unwrap();
        let missing_text = missing_workspace
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let missing_db = crate::storage::paths::data_file(crate::storage::paths::DB_GIT);
        assert!(!missing_db.exists());
        assert!(knowledge_snapshot(&missing_text, 0, 16).is_err());
        assert!(!missing_db.exists());
    }
}
