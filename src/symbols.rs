//! Índice leve de símbolos Rust e referências entre funções.
//! Parser lexical conservador: não executa código e não altera arquivos do projeto.
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const MAX_FILES: usize = 3000;
const MAX_BYTES: u64 = 1_000_000;

#[derive(Clone, Debug)]
struct Token {
    text: String,
    line: usize,
}

#[derive(Clone, Debug)]
struct Symbol {
    name: String,
    kind: String,
    line_start: usize,
    line_end: usize,
}

fn tokenize(src: &str) -> Vec<Token> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut line = 1;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            let mut depth = 1;
            while i < b.len() && depth > 0 {
                if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if b[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        // Lifetimes Rust ('a, 'static) são pontuação + identificador, não literais.
        if c == b'\''
            && i + 2 < b.len()
            && (b[i + 2] == b'\'' || (b[i + 1] == b'\\' && i + 3 < b.len() && b[i + 3] == b'\''))
        {
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    i = (i + 2).min(b.len());
                    continue;
                }
                if b[i] == b'\'' {
                    i += 1;
                    break;
                }
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            continue;
        }
        if c == b'"' {
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    i = (i + 2).min(b.len());
                    continue;
                }
                if b[i] == b'"' {
                    i += 1;
                    break;
                }
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            continue;
        }
        if c.is_ascii_alphanumeric() || c == b'_' {
            let start = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Token {
                text: String::from_utf8_lossy(&b[start..i]).into_owned(),
                line,
            });
            continue;
        }
        out.push(Token {
            text: (c as char).to_string(),
            line,
        });
        i += 1;
    }
    out
}

fn parse_symbols(src: &str) -> (Vec<Symbol>, Vec<(String, usize)>) {
    let t = tokenize(src);
    let mut syms = Vec::new();
    let mut calls = Vec::new();
    let mut i = 0;
    while i < t.len() {
        let mut j = i;
        if t[i].text == "pub" {
            j += 1;
            if j < t.len() && t[j].text == "(" {
                while j < t.len() && t[j].text != ")" {
                    j += 1;
                }
                j += 1;
            }
        }
        if j < t.len() && t[j].text == "async" {
            j += 1;
        }
        if j < t.len() && t[j].text == "unsafe" {
            j += 1;
        }
        if j < t.len() && t[j].text == "fn" && j + 1 < t.len() {
            let name = t[j + 1].text.clone();
            if name
                .chars()
                .next()
                .map_or(false, |c| c.is_ascii_alphabetic() || c == '_')
            {
                let start = t[i].line;
                let mut end = start;
                let mut brace = 0i32;
                let mut opened = false;
                let mut k = j + 2;
                while k < t.len() {
                    end = t[k].line;
                    if t[k].text == "{" {
                        brace += 1;
                        opened = true;
                    }
                    if t[k].text == "}" {
                        brace -= 1;
                        if opened && brace == 0 {
                            break;
                        }
                    }
                    if !opened && t[k].text == ";" {
                        break;
                    }
                    k += 1;
                }
                syms.push(Symbol {
                    name: name.clone(),
                    kind: "function".into(),
                    line_start: start,
                    line_end: end,
                });
                i = j + 2;
            }
        } else if j < t.len()
            && ["struct", "enum", "trait", "type", "const", "static", "mod"]
                .contains(&t[j].text.as_str())
            && j + 1 < t.len()
        {
            let name = t[j + 1].text.clone();
            if name
                .chars()
                .next()
                .map_or(false, |c| c.is_ascii_alphabetic() || c == '_')
            {
                syms.push(Symbol {
                    name,
                    kind: t[j].text.clone(),
                    line_start: t[i].line,
                    line_end: t[j + 1].line,
                });
            }
        }
        i += 1;
    }
    let excluded: HashSet<&str> = [
        "if",
        "while",
        "for",
        "match",
        "loop",
        "fn",
        "Some",
        "Ok",
        "Err",
        "format",
        "vec",
        "print",
        "println",
        "eprintln",
        "assert",
        "assert_eq",
        "debug_assert",
        "return",
        "sizeof",
    ]
    .into_iter()
    .collect();
    for w in t.windows(2) {
        if w[1].text == "("
            && w[0]
                .text
                .chars()
                .next()
                .map_or(false, |c| c.is_ascii_alphabetic() || c == '_')
            && !excluded.contains(w[0].text.as_str())
        {
            calls.push((w[0].text.clone(), w[0].line));
        }
    }
    (syms, calls)
}

fn collect_rs(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    if out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Some(n) = p.file_name().and_then(|x| x.to_str()) else {
            continue;
        };
        if n == "target" || n == ".git" || n == "node_modules" || n == "vendor" {
            continue;
        }
        if p.is_dir() {
            collect_rs(root, &p, out);
        } else if p.extension().and_then(|x| x.to_str()) == Some("rs") && p.starts_with(root) {
            out.push(p);
            if out.len() >= MAX_FILES {
                return;
            }
        }
    }
}

/// Banco exclusivo do índice técnico de símbolos e chamadas.
fn db_path() -> PathBuf {
    crate::storage::paths::data_file(crate::storage::paths::DB_SYMBOLS)
}

const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE code_symbols(
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('function','struct','enum','trait','type','const','static','mod')),
    line_start INTEGER NOT NULL CHECK(line_start > 0),
    line_end INTEGER NOT NULL CHECK(line_end >= line_start),
    PRIMARY KEY(repo_id,path,name,kind)
);
CREATE INDEX idx_code_symbols_name ON code_symbols(repo_id,name);
CREATE INDEX idx_code_symbols_path ON code_symbols(repo_id,path,line_start);
CREATE TABLE code_calls(
    repo_id TEXT NOT NULL,
    caller_path TEXT NOT NULL,
    caller_name TEXT NOT NULL,
    target_name TEXT NOT NULL,
    line INTEGER NOT NULL CHECK(line > 0),
    PRIMARY KEY(repo_id,caller_path,caller_name,target_name,line)
);
CREATE INDEX idx_code_calls_target ON code_calls(repo_id,target_name);
CREATE INDEX idx_code_calls_caller ON code_calls(repo_id,caller_path,caller_name);
";

/// Inicializa apenas um arquivo vazio ou um symbols.sqlite3 criado por este contrato.
/// Bancos com versão desconhecida ou objetos preexistentes não são alterados.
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
        return Err(format!("symbols.sqlite3 possui user_version={version}; esperado {SCHEMA_VERSION}. Nenhuma alteração foi feita."));
    }
    let objects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
        [], |row| row.get(0)
    ).map_err(|e| e.to_string())?;
    if objects != 0 {
        return Err("symbols.sqlite3 já contém objetos sem versão reconhecida. O banco foi preservado sem alterações.".into());
    }
    conn.execute_batch(&format!(
        "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
    ))
    .map_err(|e| e.to_string())?;
    validate_schema(&conn)
}

fn validate_schema(conn: &Connection) -> Result<(), String> {
    for table in ["code_symbols", "code_calls"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists != 1 {
            return Err(format!(
                "Schema symbols.sqlite3 inválido: tabela {table} ausente."
            ));
        }
    }
    Ok(())
}

fn connect() -> Result<Connection, String> {
    initialize()?;
    let c = Connection::open(db_path()).map_err(|e| e.to_string())?;
    c.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    c.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(|e| e.to_string())?;
    Ok(c)
}
fn repo_id(root: &Path) -> String {
    Sha256::digest(root.to_string_lossy().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Snapshot paginado do índice técnico para consumidores de conhecimento.
/// Abre symbols.sqlite3 estritamente em modo read-only; nunca indexa nem inicializa.
pub fn knowledge_snapshot(
    workspace: &str,
    symbol_offset: usize,
    call_offset: usize,
    limit: usize,
) -> Result<Value, String> {
    use rusqlite::OpenFlags;

    let root = PathBuf::from(workspace)
        .canonicalize()
        .map_err(|error| format!("Workspace indisponível: {error}"))?;
    if !root.is_dir() {
        return Err("O workspace informado não é um diretório.".into());
    }

    let path = db_path();
    if !path.is_file() {
        return Err("Banco symbols.sqlite3 ausente; a consulta não criou um arquivo.".into());
    }
    let conn =
        Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|error| {
            format!("Não foi possível abrir symbols.sqlite3 somente para leitura: {error}")
        })?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version != SCHEMA_VERSION {
        return Err(format!("Versão do banco symbols.sqlite3 não reconhecida: {version}; esperado {SCHEMA_VERSION}."));
    }
    validate_schema(&conn)?;

    let id = repo_id(&root);
    let limit = limit.clamp(1, 256) as i64;
    let symbol_offset = symbol_offset.min(i64::MAX as usize) as i64;
    let call_offset = call_offset.min(i64::MAX as usize) as i64;

    let mut symbol_stmt = conn
        .prepare(
            "SELECT path,name,kind,line_start,line_end FROM code_symbols
         WHERE repo_id=?1 ORDER BY path,line_start,name LIMIT ?2 OFFSET ?3",
        )
        .map_err(|e| e.to_string())?;
    let symbol_rows = symbol_stmt
        .query_map(params![id, limit + 1, symbol_offset], |row| {
            Ok(json!({
                "path": row.get::<_, String>(0)?,
                "name": row.get::<_, String>(1)?,
                "kind": row.get::<_, String>(2)?,
                "line_start": row.get::<_, i64>(3)?,
                "line_end": row.get::<_, i64>(4)?
            }))
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    drop(symbol_stmt);

    let mut call_stmt = conn
        .prepare(
            "SELECT caller_path,caller_name,target_name,line FROM code_calls
         WHERE repo_id=?1 ORDER BY caller_path,caller_name,line,target_name LIMIT ?2 OFFSET ?3",
        )
        .map_err(|e| e.to_string())?;
    let call_rows = call_stmt
        .query_map(params![id, limit + 1, call_offset], |row| {
            Ok(json!({
                "caller_path": row.get::<_, String>(0)?,
                "caller": row.get::<_, String>(1)?,
                "target": row.get::<_, String>(2)?,
                "line": row.get::<_, i64>(3)?
            }))
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let has_more_symbols = symbol_rows.len() > limit as usize;
    let has_more_calls = call_rows.len() > limit as usize;
    Ok(json!({
        "workspace": root.to_string_lossy(),
        "repo_id": id,
        "symbol_offset": symbol_offset,
        "call_offset": call_offset,
        "symbols": symbol_rows.into_iter().take(limit as usize).collect::<Vec<_>>(),
        "calls": call_rows.into_iter().take(limit as usize).collect::<Vec<_>>(),
        "has_more_symbols": has_more_symbols,
        "has_more_calls": has_more_calls
    }))
}

pub fn index(workspace: &str) -> Result<Value, String> {
    let root = PathBuf::from(workspace)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let id = repo_id(&root);
    let mut files = Vec::new();
    collect_rs(&root, &root, &mut files);
    let db = connect()?;
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM code_symbols WHERE repo_id=?1", [&id])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM code_calls WHERE repo_id=?1", [&id])
        .map_err(|e| e.to_string())?;
    let mut file_count = 0;
    let mut symbol_count = 0;
    let mut call_count = 0;
    let mut skipped = Vec::new();
    for p in files {
        let meta = match fs::metadata(&p) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.len() > MAX_BYTES {
            skipped.push(
                p.strip_prefix(&root)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .to_string(),
            );
            continue;
        }
        let src = match fs::read_to_string(&p) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let (symbols, calls) = parse_symbols(&src);
        let rel = p
            .strip_prefix(&root)
            .unwrap_or(&p)
            .to_string_lossy()
            .to_string();
        let mut fn_names = Vec::new();
        for s in &symbols {
            tx.execute("INSERT OR REPLACE INTO code_symbols(repo_id,path,name,kind,line_start,line_end) VALUES(?1,?2,?3,?4,?5,?6)",params![id,rel,s.name,s.kind,s.line_start as i64,s.line_end as i64]).map_err(|e|e.to_string())?;
            if s.kind == "function" {
                fn_names.push(s.name.clone());
            }
            symbol_count += 1;
        }
        for (target, line) in calls {
            let caller = symbols
                .iter()
                .filter(|s| s.kind == "function" && s.line_start <= line && s.line_end >= line)
                .min_by_key(|s| s.line_end - s.line_start);
            if let Some(caller) = caller {
                tx.execute("INSERT OR IGNORE INTO code_calls(repo_id,caller_path,caller_name,target_name,line) VALUES(?1,?2,?3,?4,?5)",params![id,rel,caller.name,target,line as i64]).map_err(|e|e.to_string())?;
                call_count += 1;
            }
        }
        file_count += 1;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(
        json!({"success":true,"repo_id":id,"files_indexed":file_count,"symbols_indexed":symbol_count,"call_references_indexed":call_count,"skipped_large_files":skipped,"language":"Rust","note":"Análise lexical conservadora. Chamadas são referências por nome, não resolução semântica completa; macros e métodos podem gerar ambiguidades."}),
    )
}

pub fn impact(workspace: &str, path: &str) -> Result<Value, String> {
    let root = PathBuf::from(workspace)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let id = repo_id(&root);
    let db = connect()?;
    let target = Path::new(path);
    let abs = if target.is_absolute() {
        target.to_path_buf()
    } else {
        root.join(target)
    };
    let abs = abs
        .canonicalize()
        .map_err(|e| format!("Arquivo não encontrado: {e}"))?;
    if !abs.starts_with(&root) || abs.extension().and_then(|x| x.to_str()) != Some("rs") {
        return Err("Informe um arquivo .rs dentro da pasta autorizada.".into());
    }
    let rel = abs
        .strip_prefix(&root)
        .unwrap()
        .to_string_lossy()
        .to_string();
    let mut st=db.prepare("SELECT name,kind,line_start,line_end FROM code_symbols WHERE repo_id=?1 AND path=?2 ORDER BY line_start").map_err(|e|e.to_string())?;
    let symbols=st.query_map(params![id,rel],|r|Ok(json!({"name":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"line_start":r.get::<_,i64>(2)?,"line_end":r.get::<_,i64>(3)?}))).map_err(|e|e.to_string())?.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())?;
    let mut callers = Vec::new();
    let mut names = HashSet::new();
    for s in &symbols {
        if s["kind"] == "function" {
            if let Some(n) = s["name"].as_str() {
                names.insert(n.to_string());
            }
        }
    }
    for name in names {
        let mut q=db.prepare("SELECT caller_path,caller_name,target_name,line FROM code_calls WHERE repo_id=?1 AND target_name=?2 AND caller_path<>?3 ORDER BY caller_path,caller_name LIMIT 300").map_err(|e|e.to_string())?;
        let rows=q.query_map(params![id,name,rel],|r|Ok(json!({"caller_path":r.get::<_,String>(0)?,"caller":r.get::<_,String>(1)?,"target":r.get::<_,String>(2)?,"line":r.get::<_,i64>(3)?}))).map_err(|e|e.to_string())?;
        callers.extend(rows.flatten());
    }
    Ok(
        json!({"success":true,"path":rel,"symbols":symbols,"external_callers":callers,"caller_count":callers.len(),"note":"Índice precisa ser atualizado após alterações no código. Referências por nome podem ser ambíguas; confirme os locais antes de editar."}),
    )
}

/// Relaciona as linhas novas do diff do HEAD com os símbolos do índice atual.
/// Restrito ao HEAD para não comparar linhas históricas com posições atuais.
pub fn changed_symbols(workspace: &str, path: &str) -> Result<Value, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let root = PathBuf::from(workspace)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let abs = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        root.join(path)
    };
    let abs = abs
        .canonicalize()
        .map_err(|e| format!("Arquivo não encontrado: {e}"))?;
    if !abs.starts_with(&root) || abs.extension().and_then(|x| x.to_str()) != Some("rs") {
        return Err("Informe um arquivo .rs dentro da pasta autorizada.".into());
    }
    let rel = abs
        .strip_prefix(&root)
        .unwrap()
        .to_string_lossy()
        .to_string();
    let mut cmd = Command::new("git");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG",
        "GIT_CONFIG_PARAMETERS",
        "GIT_PREFIX",
    ] {
        cmd.env_remove(key);
    }
    let head = cmd
        .arg("-C")
        .arg(&root)
        .args(["rev-parse", "HEAD"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !head.status.success() {
        return Err("Pasta autorizada não é um repositório Git válido.".into());
    }
    let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
    let mut cmd = Command::new("git");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG",
        "GIT_CONFIG_PARAMETERS",
        "GIT_PREFIX",
    ] {
        cmd.env_remove(key);
    }
    cmd.arg("-C")
        .arg(&root)
        .args([
            "diff",
            "--no-ext-diff",
            "--no-color",
            "--unified=0",
            "HEAD^",
            "HEAD",
            "--",
        ])
        .arg(&rel)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    child
        .stdout
        .take()
        .ok_or("Git stdout indisponível")?
        .take(1_000_001)
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(
            "Não foi possível obter diff do HEAD (o repositório pode ter apenas um commit).".into(),
        );
    }
    if out.len() > 1_000_000 {
        return Err("Diff excede o limite de 1 MB.".into());
    }
    let diff = String::from_utf8_lossy(&out);
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for line in diff.lines() {
        if !line.starts_with("@@ ") {
            continue;
        }
        if let Some(pos) = line.find(" +") {
            let rest = &line[pos + 2..];
            if let Some(end) = rest.find(" @@") {
                let spec = &rest[..end];
                let mut p = spec.split(',');
                if let Ok(start) = p.next().unwrap_or("").parse::<usize>() {
                    let count = p.next().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
                    if count > 0 {
                        ranges.push((start, start.saturating_add(count.saturating_sub(1))));
                    }
                }
            }
        }
    }
    let db = connect()?;
    let id = repo_id(&root);
    let mut st=db.prepare("SELECT name,kind,line_start,line_end FROM code_symbols WHERE repo_id=?1 AND path=?2 ORDER BY line_start").map_err(|e|e.to_string())?;
    let rows=st.query_map(params![id,rel],|r|Ok(json!({"name":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"line_start":r.get::<_,i64>(2)?,"line_end":r.get::<_,i64>(3)?}))).map_err(|e|e.to_string())?;
    let symbols = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    let changed: Vec<Value> = symbols
        .into_iter()
        .filter(|s| {
            let a = s["line_start"].as_u64().unwrap_or(0) as usize;
            let b = s["line_end"].as_u64().unwrap_or(0) as usize;
            ranges.iter().any(|(x, y)| a <= *y && b >= *x)
        })
        .collect();
    let changed_count = changed.len();
    Ok(
        json!({"success":true,"operation":"git_changed_symbols","head":head,"path":rel,"changed_line_ranges":ranges.iter().map(|(a,b)|json!({"start":a,"end":b})).collect::<Vec<_>>(),"symbols_overlapping_changes":changed,"symbol_count":changed_count,"note":"Compara apenas as linhas novas do diff HEAD^..HEAD com o índice de símbolos atual. Reindexe o projeto no HEAD antes da análise. Símbolos removidos ou somente linhas removidas não aparecem; funções que apenas chamam símbolos afetados exigem análise de impacto separada."}),
    )
}
pub async fn changed_symbols_async(workspace: String, path: String) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || changed_symbols(&workspace, &path))
        .await
        .map_err(|e| e.to_string())?
}

pub async fn index_async(workspace: String) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || index(&workspace))
        .await
        .map_err(|e| e.to_string())?
}
pub async fn impact_async(workspace: String, path: String) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || impact(&workspace, &path))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_function_spans_and_call_references() {
        let source = r#"
            // fn fake() { ignored(); }
            fn target() { }
            fn caller() {
                target();
                let _s = "not_a_call()";
            }
        "#;
        let (symbols, calls) = parse_symbols(source);
        assert!(symbols
            .iter()
            .any(|s| s.name == "target" && s.kind == "function"));
        assert!(symbols
            .iter()
            .any(|s| s.name == "caller" && s.kind == "function"));
        assert!(calls.iter().any(|(name, _)| name == "target"));
        assert!(!calls
            .iter()
            .any(|(name, _)| name == "fake" || name == "ignored" || name == "not_a_call"));
    }

    #[test]
    fn extracts_non_function_declarations() {
        let (symbols, _) = parse_symbols("struct Bird {} enum State { Ready } trait Fly {} type Id = u64; const LIMIT: usize = 3;");
        for expected in ["Bird", "State", "Fly", "Id", "LIMIT"] {
            assert!(
                symbols.iter().any(|s| s.name == expected),
                "missing {expected}"
            );
        }
    }

    #[test]
    fn creates_versioned_symbols_database_and_passes_integrity_check() {
        let _dir = crate::storage::paths::TestDataDir::new("symbols-schema");
        initialize().unwrap();
        let conn = Connection::open(db_path()).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
        for table in ["code_symbols", "code_calls"] {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing table {table}");
        }
    }

    #[test]
    fn refuses_unknown_nonempty_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("symbols-unknown");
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
