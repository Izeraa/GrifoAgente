//! Projetos: leitura controlada, inventário, conteúdo textual e índice de símbolos.
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

const DB: &str = crate::storage::paths::DB_PROJECTS;
const MAX_FILES: usize = 3000;
const MAX_DEPTH: usize = 16;
const MAX_FILE_BYTES: u64 = 256 * 1024;
const MAX_TOTAL_BYTES: u64 = 20 * 1024 * 1024;
const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE projects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    root_path TEXT NOT NULL UNIQUE,
    last_scan TEXT,
    file_count INTEGER NOT NULL DEFAULT 0,
    symbol_count INTEGER NOT NULL DEFAULT 0,
    total_bytes INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE project_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL,
    relative_path TEXT NOT NULL,
    extension TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    line_count INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    content TEXT,
    indexed_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(project_id, relative_path),
    FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE TABLE project_symbols (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL,
    relative_path TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    line INTEGER NOT NULL,
    signature TEXT NOT NULL DEFAULT '',
    FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE
);
CREATE INDEX idx_project_files_path ON project_files(project_id, relative_path);
CREATE INDEX idx_project_symbols_name ON project_symbols(project_id, name);
CREATE INDEX idx_project_symbols_file ON project_symbols(project_id, relative_path);
";

fn open_connection() -> Result<Connection, String> {
    let path = crate::storage::paths::data_file(DB);
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(|e| e.to_string())?;
    Ok(conn)
}

fn validate_schema(conn: &Connection) -> Result<(), String> {
    for table in ["projects", "project_files", "project_symbols"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists != 1 {
            return Err(format!(
                "Schema projects.sqlite3 inválido: tabela {table} ausente."
            ));
        }
    }
    Ok(())
}

pub fn initialize() -> Result<(), String> {
    let conn = open_connection()?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version == SCHEMA_VERSION {
        validate_schema(&conn)?;
    } else {
        if version != 0 {
            return Err(format!(
                "projects.sqlite3 possui user_version={version}; esperado {SCHEMA_VERSION}."
            ));
        }
        let objects: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
            [], |row| row.get(0)
        ).map_err(|e| e.to_string())?;
        if objects != 0 {
            return Err("projects.sqlite3 contém objetos sem versão reconhecida; preservado sem alterações.".into());
        }
        conn.execute_batch(&format!(
            "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
        ))
        .map_err(|e| e.to_string())?;
        validate_schema(&conn)?;
    }
    conn.execute_batch("PRAGMA journal_mode=WAL;")
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn connect() -> Result<Connection, String> {
    initialize()?;
    open_connection()
}

#[derive(Serialize)]
struct ProjectRow {
    id: i64,
    name: String,
    root_path: String,
    last_scan: Option<String>,
    file_count: i64,
    symbol_count: i64,
    total_bytes: i64,
}

fn row_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectRow> {
    Ok(ProjectRow {
        id: row.get(0)?,
        name: row.get(1)?,
        root_path: row.get(2)?,
        last_scan: row.get(3)?,
        file_count: row.get(4)?,
        symbol_count: row.get(5)?,
        total_bytes: row.get(6)?,
    })
}

pub fn list() -> Result<Value, String> {
    initialize()?;
    let conn = connect()?;
    let mut stmt = conn.prepare("SELECT id,name,root_path,last_scan,file_count,symbol_count,total_bytes FROM projects ORDER BY name COLLATE NOCASE").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], row_project).map_err(|e| e.to_string())?;
    let projects = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    Ok(json!({"success":true,"projects":projects}))
}

pub fn create(name: &str, root: &Path) -> Result<Value, String> {
    initialize()?;
    let name = name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err("Nome do projeto inválido (1 a 100 caracteres).".into());
    }
    let root = root
        .canonicalize()
        .map_err(|_| "A pasta escolhida não existe ou não pode ser acessada.".to_string())?;
    if !root.is_dir() {
        return Err("A raiz do projeto precisa ser uma pasta.".into());
    }
    let conn = connect()?;
    conn.execute(
        "INSERT INTO projects(name,root_path) VALUES(?1,?2)",
        params![name, root.to_string_lossy()],
    )
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            "Essa pasta já está cadastrada como projeto.".to_string()
        } else {
            e.to_string()
        }
    })?;
    let id = conn.last_insert_rowid();
    refresh(id)
}

pub fn get(id: i64) -> Result<Value, String> {
    initialize()?;
    let conn = connect()?;
    let project = conn.query_row("SELECT id,name,root_path,last_scan,file_count,symbol_count,total_bytes FROM projects WHERE id=?1", [id], row_project)
        .map_err(|_| "Projeto não encontrado.".to_string())?;
    Ok(json!({"success":true,"project":project}))
}

pub fn files(id: i64, directory: &str) -> Result<Value, String> {
    initialize()?;
    let conn = connect()?;
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1)",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !exists {
        return Err("Projeto não encontrado.".into());
    }
    let prefix = if directory.trim().is_empty() {
        String::new()
    } else {
        format!("{}/", directory.trim_matches('/'))
    };
    let mut stmt = conn.prepare("SELECT relative_path,extension,size_bytes,line_count,sha256 FROM project_files WHERE project_id=?1 AND relative_path LIKE ?2 ORDER BY relative_path COLLATE NOCASE LIMIT 500")
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![id, format!("{prefix}%")], |r| Ok(json!({
        "path":r.get::<_,String>(0)?, "extension":r.get::<_,String>(1)?,
        "size_bytes":r.get::<_,i64>(2)?, "line_count":r.get::<_,i64>(3)?, "sha256":r.get::<_,String>(4)?
    }))).map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    let mut folders = std::collections::BTreeSet::new();
    for row in rows {
        let item = row.map_err(|e| e.to_string())?;
        let path = item["path"].as_str().unwrap_or("");
        let rest = path.strip_prefix(&prefix).unwrap_or(path);
        if let Some((folder, _)) = rest.split_once('/') {
            folders.insert(folder.to_string());
        } else {
            items.push(item);
        }
    }
    let truncated = items.len() >= 500;
    Ok(
        json!({"success":true,"files":items,"folders":folders,"directory":directory,"truncated":truncated}),
    )
}

pub fn read_file(id: i64, relative: &str) -> Result<Value, String> {
    initialize()?;
    let conn = connect()?;
    let (content, hash, line_count): (Option<String>, String, i64) = conn.query_row(
        "SELECT content,sha256,line_count FROM project_files WHERE project_id=?1 AND relative_path=?2",
        params![id, relative], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))
    ).map_err(|_| "Arquivo não encontrado no índice do projeto.".to_string())?;
    let content = content.ok_or_else(|| {
        "Este arquivo não é texto compatível ou excede o limite de leitura.".to_string()
    })?;
    Ok(
        json!({"success":true,"path":relative,"content":content,"sha256":hash,"line_count":line_count}),
    )
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn symbols_for(path: &str, content: &str) -> Vec<(String, String, i64, String)> {
    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut out = Vec::new();
    for (index, raw) in content.lines().enumerate() {
        let line = raw.trim();
        let found = if ext == "py" || ext == "pyi" {
            line.strip_prefix("def ")
                .or_else(|| line.strip_prefix("async def "))
                .map(|s| ("function", s))
        } else if ext == "rs" {
            line.strip_prefix("pub async fn ")
                .or_else(|| line.strip_prefix("async fn "))
                .or_else(|| line.strip_prefix("pub fn "))
                .or_else(|| line.strip_prefix("fn "))
                .map(|s| ("function", s))
                .or_else(|| {
                    line.strip_prefix("pub struct ")
                        .or_else(|| line.strip_prefix("struct "))
                        .map(|s| ("struct", s))
                })
                .or_else(|| {
                    line.strip_prefix("pub enum ")
                        .or_else(|| line.strip_prefix("enum "))
                        .map(|s| ("enum", s))
                })
                .or_else(|| {
                    line.strip_prefix("pub trait ")
                        .or_else(|| line.strip_prefix("trait "))
                        .map(|s| ("trait", s))
                })
                .or_else(|| line.strip_prefix("mod ").map(|s| ("module", s)))
        } else if ["js", "jsx", "ts", "tsx", "mjs", "cjs"].contains(&ext.as_str()) {
            line.strip_prefix("function ")
                .or_else(|| line.strip_prefix("async function "))
                .map(|s| ("function", s))
                .or_else(|| line.strip_prefix("class ").map(|s| ("class", s)))
        } else if ["kt", "kts", "java"].contains(&ext.as_str()) {
            line.strip_prefix("fun ")
                .map(|s| ("function", s))
                .or_else(|| line.strip_prefix("class ").map(|s| ("class", s)))
                .or_else(|| line.strip_prefix("interface ").map(|s| ("interface", s)))
        } else if ext == "go" {
            line.strip_prefix("func ")
                .map(|s| ("function", s))
                .or_else(|| line.strip_prefix("type ").map(|s| ("type", s)))
        } else if ["c", "h", "cc", "cpp", "hpp"].contains(&ext.as_str()) {
            if line.contains('(')
                && line.contains(')')
                && !line.starts_with("//")
                && !line.starts_with('#')
            {
                line.find('(').map(|at| {
                    let head = line[..at].trim();
                    let name = head.split_whitespace().last().unwrap_or("");
                    if !name.is_empty()
                        && !["if", "for", "while", "switch", "return"].contains(&name)
                    {
                        ("function", &line[line.find(name).unwrap_or(0)..])
                    } else {
                        ("", "")
                    }
                })
            } else {
                None
            }
        } else {
            None
        };
        if let Some((kind, signature)) = found {
            let name = signature
                .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
                .next()
                .unwrap_or("")
                .trim();
            if !name.is_empty() {
                out.push((
                    name.to_string(),
                    kind.to_string(),
                    (index + 1) as i64,
                    signature.chars().take(240).collect(),
                ));
            }
        }
    }
    out
}

fn scan(id: i64, root: PathBuf) -> Result<Value, String> {
    let conn = connect()?;
    let mut pending = vec![(root.clone(), 0usize)];
    let mut entries = Vec::new();
    let mut total = 0u64;
    let ignored = [
        ".git",
        "target",
        "node_modules",
        "vendor",
        ".cache",
        "dist",
        "build",
        "GrifoAgente",
    ];
    let mut truncated = false;
    while let Some((dir, depth)) = pending.pop() {
        if depth > MAX_DEPTH {
            truncated = true;
            continue;
        }
        let read =
            fs::read_dir(&dir).map_err(|_| format!("Não foi possível ler: {}", dir.display()))?;
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower_name = name.to_lowercase();
            let extension = Path::new(&name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let sensitive_name = [
                "id_rsa",
                "id_ed25519",
                "credentials.json",
                "secrets.json",
                "secrets.yaml",
                "secrets.yml",
            ]
            .contains(&lower_name.as_str());
            let sensitive_extension = ["pem", "key", "p12", "pfx"].contains(&extension.as_str());
            if ignored.contains(&name.as_str())
                || name.starts_with('.')
                || sensitive_name
                || sensitive_extension
            {
                continue;
            }
            let ft = match entry.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                pending.push((entry.path(), depth + 1));
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            if entries.len() >= MAX_FILES {
                truncated = true;
                break;
            }
            let path = entry.path();
            let rel = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let size = meta.len();
            let ext = Path::new(&name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let content = if size <= MAX_FILE_BYTES && total.saturating_add(size) <= MAX_TOTAL_BYTES
            {
                match fs::read(&path) {
                    Ok(bytes) if !bytes.contains(&0) => String::from_utf8(bytes).ok(),
                    _ => None,
                }
            } else {
                None
            };
            if content.is_some() {
                total = total.saturating_add(size);
            }
            let hash = if let Some(ref text) = content {
                sha256(text.as_bytes())
            } else {
                String::new()
            };
            let lines = content
                .as_ref()
                .map(|s| s.lines().count() as i64)
                .unwrap_or(0);
            let symbols = content
                .as_ref()
                .map(|s| symbols_for(&rel, s))
                .unwrap_or_default();
            entries.push((rel, ext, size as i64, lines, hash, content, symbols));
        }
        if truncated {
            break;
        }
    }
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM project_files WHERE project_id=?1", [id])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM project_symbols WHERE project_id=?1", [id])
        .map_err(|e| e.to_string())?;
    let mut symbol_count = 0usize;
    let mut stored_bytes = 0u64;
    for (path, ext, size, lines, hash, content, symbols) in &entries {
        stored_bytes =
            stored_bytes.saturating_add(content.as_ref().map(|s| s.len() as u64).unwrap_or(0));
        tx.execute("INSERT INTO project_files(project_id,relative_path,extension,size_bytes,line_count,sha256,content) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id,path,ext,size,lines,hash,content]).map_err(|e| e.to_string())?;
        for (name, kind, line, signature) in symbols {
            tx.execute("INSERT INTO project_symbols(project_id,relative_path,name,kind,line,signature) VALUES(?1,?2,?3,?4,?5,?6)",
                params![id,path,name,kind,line,signature]).map_err(|e| e.to_string())?;
            symbol_count += 1;
        }
    }
    tx.execute("UPDATE projects SET last_scan=datetime('now'),file_count=?1,symbol_count=?2,total_bytes=?3 WHERE id=?4",
        params![entries.len() as i64,symbol_count as i64,stored_bytes as i64,id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(
        json!({"success":true,"project_id":id,"files":entries.len(),"symbols":symbol_count,"stored_text_bytes":stored_bytes,
        "truncated":truncated,"limits":{"max_files":MAX_FILES,"max_depth":MAX_DEPTH,"max_file_bytes":MAX_FILE_BYTES,"max_total_text_bytes":MAX_TOTAL_BYTES}}),
    )
}

pub fn refresh(id: i64) -> Result<Value, String> {
    initialize()?;
    let conn = connect()?;
    let root: String = conn
        .query_row("SELECT root_path FROM projects WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .map_err(|_| "Projeto não encontrado.".to_string())?;
    let root = PathBuf::from(root)
        .canonicalize()
        .map_err(|_| "A pasta raiz do projeto não está disponível.".to_string())?;
    drop(conn);
    tokio_not_used_scan(id, root)
}
fn tokio_not_used_scan(id: i64, root: PathBuf) -> Result<Value, String> {
    scan(id, root)
}

pub fn create_under_workspace(
    name: &str,
    relative: &str,
    workspace: &str,
) -> Result<Value, String> {
    let base = PathBuf::from(workspace)
        .canonicalize()
        .map_err(|_| "Pasta de trabalho não disponível.".to_string())?;
    let requested = if relative.trim().is_empty() {
        base.clone()
    } else {
        base.join(relative)
    };
    let root = requested
        .canonicalize()
        .map_err(|_| "A pasta selecionada não existe.".to_string())?;
    if !root.starts_with(&base) {
        return Err("O projeto precisa ficar dentro da pasta de trabalho autorizada.".into());
    }
    create(name, &root)
}

pub fn read_symbols(id: i64, path: Option<&str>) -> Result<Value, String> {
    initialize()?;
    let conn = connect()?;
    let mut stmt = conn.prepare("SELECT relative_path,name,kind,line,signature FROM project_symbols WHERE project_id=?1 AND (?2 IS NULL OR relative_path=?2) ORDER BY relative_path,line")
        .map_err(|e|e.to_string())?;
    let rows=stmt.query_map(params![id,path],|r|Ok(json!({"path":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"line":r.get::<_,i64>(3)?,"signature":r.get::<_,String>(4)?}))).map_err(|e|e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(json!({"success":true,"symbols":out}))
}

/// Busca símbolos já indexados, restritos a projetos dentro da pasta autorizada.
/// Não reconstrói o índice nem lê o conteúdo dos arquivos.
pub fn search_symbols(workspace: &str, terms: &[String], limit: usize) -> Result<Value, String> {
    initialize()?;
    let root = PathBuf::from(workspace)
        .canonicalize()
        .map_err(|_| "Pasta de trabalho indisponível.".to_string())?;
    let conn = connect()?;
    let mut hits: HashMap<String, (usize, Value)> = HashMap::new();
    for term in terms.iter().take(24) {
        let term = term.trim().to_lowercase();
        if term.len() < 4 {
            continue;
        }
        let pattern = format!("%{}%", term);
        let mut stmt = conn.prepare(
            "SELECT p.id,p.name,p.root_path,p.last_scan,s.relative_path,s.name,s.kind,s.line,s.signature
             FROM project_symbols s JOIN projects p ON p.id=s.project_id
             WHERE lower(s.name) LIKE ?1 OR lower(s.signature) LIKE ?1 OR lower(s.relative_path) LIKE ?1
             ORDER BY p.name,s.relative_path,s.line LIMIT ?2"
        ).map_err(|e|e.to_string())?;
        let rows = stmt
            .query_map(params![pattern, limit.clamp(1, 100) as i64], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, String>(8)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (project_id, project, project_root, last_scan, path, name, kind, line, signature) =
                row.map_err(|e| e.to_string())?;
            let project_root = match PathBuf::from(project_root).canonicalize() {
                Ok(path) if path.starts_with(&root) => path,
                _ => continue,
            };
            let _ = project_root;
            let key = format!("{project_id}:{path}:{name}:{kind}");
            let value = json!({
                "project":project,"last_scan":last_scan,"path":path,
                "name":name,"kind":kind,"line":line,"signature":signature
            });
            hits.entry(key)
                .and_modify(|entry| entry.0 += 1)
                .or_insert((1, value));
        }
    }
    let mut ranked: Vec<(usize, Value)> = hits.into_values().collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    let symbols: Vec<Value> = ranked
        .into_iter()
        .take(limit.clamp(1, 100))
        .map(|(score, mut value)| {
            value["keyword_matches"] = json!(score);
            value
        })
        .collect();
    Ok(json!({"success":true,"symbols":symbols,"terms_considered":terms.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_common_function_declarations() {
        let rust = "pub fn hello() {}\npub struct World {}\n";
        let found = symbols_for("src/lib.rs", rust);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0, "hello");
        assert_eq!(found[1].1, "struct");
        let python = symbols_for("app.py", "def run():\n    pass\n");
        assert_eq!(python[0].0, "run");
    }

    #[test]
    fn ignores_non_declaration_lines() {
        let found = symbols_for("src/lib.rs", "let value = call();\n// fn comment() {}\n");
        assert!(found.is_empty());
    }
}

#[cfg(test)]
mod database_tests {
    use super::*;

    #[test]
    fn creates_versioned_projects_database() {
        let _dir = crate::storage::paths::TestDataDir::new("projects-schema");
        initialize().unwrap();
        let conn = open_connection().unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn refuses_unknown_nonempty_projects_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("projects-unknown");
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
