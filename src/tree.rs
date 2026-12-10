//! Árvore do projeto: cada subprojeto é um arquivo .sqlite próprio em `<diretório de dados>/trees/`
//! (ver `storage::paths::trees_dir`).
//! Tabelas: tree_nodes, tree_arrows, tree_functions, tree_meta.
use rusqlite::{params, Connection, OpenFlags, Transaction};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

const IGNORE: [&str; 4] = ["target", ".git", "__pycache__", "node_modules"];
const MAX_NODES: usize = 2000;
const ARROWS: [&str; 6] = [
    "contains",
    "includes",
    "calls",
    "depends_on",
    "coexists",
    "sibling",
];

type R<T> = Result<T, String>;
fn s<E: ToString>(e: E) -> String {
    e.to_string()
}

// ---------- Dados recebidos do editor (PUT /api/trees/{nome}) ----------
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct NodeIn {
    id: i64,
    name: String,
    path: Option<String>,
    node_type: String,
    emoji: String,
    parent_id: Option<i64>,
    shape: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: String,
    idx: Vec<String>,
    link: Option<String>,
    status: String,
    percent: i64,
    note: String,
    /// Texto da layer Text: uma função por linha ("✗ " no começo = ainda falta)
    funcs: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ArrowIn {
    id: i64,
    from_node_id: i64,
    to_node_id: i64,
    arrow_type: String,
    label: Option<String>,
    arrow_style: String,
    vector_magnitude: Option<f64>,
    vector_direction: Option<f64>,
    vector_sense: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Graph {
    nodes: Vec<NodeIn>,
    arrows: Vec<ArrowIn>,
    meta: Value,
}

// ---------- Arquivos / conexão ----------
pub fn valid(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty()
        && n.chars().count() <= 40
        && !n.starts_with('.')
        && n.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
}

fn file(name: &str) -> R<PathBuf> {
    if !valid(name) {
        return Err("Nome inválido: use letras, números, espaço, - ou _ (até 40).".into());
    }
    Ok(crate::storage::paths::trees_dir().join(format!("{}.sqlite", name.trim())))
}

const SCHEMA_VERSION: i64 = 1;
const SCHEMA: &str = "
CREATE TABLE tree_nodes (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    path TEXT UNIQUE,
    node_type TEXT NOT NULL DEFAULT 'file' CHECK(node_type IN ('file','directory')),
    emoji TEXT,
    parent_id INTEGER,
    shape TEXT NOT NULL DEFAULT 'Archives',
    x REAL NOT NULL DEFAULT 0, y REAL NOT NULL DEFAULT 0,
    w REAL NOT NULL DEFAULT 220, h REAL NOT NULL DEFAULT 105,
    color TEXT NOT NULL DEFAULT '',
    idx TEXT NOT NULL DEFAULT '[]',
    link TEXT,
    status TEXT NOT NULL DEFAULT 'em andamento',
    percent INTEGER NOT NULL DEFAULT 0 CHECK(percent BETWEEN 0 AND 100),
    note TEXT NOT NULL DEFAULT ''
);
CREATE TABLE tree_arrows (
    id INTEGER PRIMARY KEY,
    from_node_id INTEGER NOT NULL REFERENCES tree_nodes(id) ON DELETE CASCADE,
    to_node_id INTEGER NOT NULL REFERENCES tree_nodes(id) ON DELETE CASCADE,
    arrow_type TEXT NOT NULL DEFAULT 'depends_on'
        CHECK(arrow_type IN ('contains','includes','calls','depends_on','coexists','sibling')),
    label TEXT,
    arrow_style TEXT NOT NULL DEFAULT 'directed'
        CHECK(arrow_style IN ('directed','bidirectional','sibling')),
    vector_magnitude REAL,
    vector_direction REAL,
    vector_sense TEXT,
    UNIQUE(from_node_id, to_node_id, arrow_type),
    CHECK(from_node_id <> to_node_id)
);
CREATE TABLE tree_functions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    node_id INTEGER NOT NULL REFERENCES tree_nodes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    signature TEXT,
    language TEXT,
    status TEXT NOT NULL DEFAULT 'exists' CHECK(status IN ('exists','missing')),
    summary TEXT,
    UNIQUE(node_id, name)
);
CREATE TABLE tree_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE INDEX idx_tree_arrows_from ON tree_arrows(from_node_id);
CREATE INDEX idx_tree_arrows_to ON tree_arrows(to_node_id);
CREATE INDEX idx_tree_functions_node ON tree_functions(node_id);
CREATE INDEX idx_tree_nodes_parent ON tree_nodes(parent_id);
";

fn validate_schema(c: &Connection) -> R<()> {
    for table in ["tree_nodes", "tree_arrows", "tree_functions", "tree_meta"] {
        let exists: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |r| r.get(0),
            )
            .map_err(s)?;
        if exists != 1 {
            return Err(format!(
                "Schema Tree.sqlite inválido: tabela {table} ausente."
            ));
        }
    }
    Ok(())
}

fn open(name: &str, create: bool) -> R<Connection> {
    let f = file(name)?;
    if !create && !f.exists() {
        return Err(format!("O subprojeto \"{}\" não existe.", name.trim()));
    }
    if create && f.exists() {
        return Err("O arquivo do subprojeto já existe.".into());
    }
    std::fs::create_dir_all(crate::storage::paths::trees_dir()).map_err(s)?;
    let c = Connection::open(&f).map_err(s)?;
    c.busy_timeout(Duration::from_secs(5)).map_err(s)?;
    c.execute_batch("PRAGMA foreign_keys=ON;").map_err(s)?;
    let version: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(s)?;
    if create {
        let objects: i64 = c.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
            [], |r| r.get(0)
        ).map_err(s)?;
        if version != 0 || objects != 0 {
            return Err("O novo arquivo Tree não está vazio; nenhum schema foi alterado.".into());
        }
        c.execute_batch(&format!(
            "BEGIN IMMEDIATE;{SCHEMA}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
        ))
        .map_err(s)?;
        validate_schema(&c)?;
    } else {
        if version != SCHEMA_VERSION {
            return Err(format!("A árvore \"{}\" não usa o schema Tree v{SCHEMA_VERSION}; foi preservada sem migração.", name.trim()));
        }
        validate_schema(&c)?;
    }
    c.execute_batch("PRAGMA journal_mode=WAL;").map_err(s)?;
    Ok(c)
}

fn open_read_only(name: &str) -> R<Connection> {
    let f = file(name)?;
    if !f.exists() {
        return Err(format!("O subprojeto \"{}\" não existe.", name.trim()));
    }
    let c = Connection::open_with_flags(
        &f,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(s)?;
    c.busy_timeout(Duration::from_secs(5)).map_err(s)?;
    c.execute_batch("PRAGMA foreign_keys=ON;").map_err(s)?;
    let version: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(s)?;
    if version != SCHEMA_VERSION {
        return Err(format!(
            "A árvore \"{}\" não usa o schema Tree v{SCHEMA_VERSION}; foi preservada sem migração.",
            name.trim()
        ));
    }
    validate_schema(&c)?;
    Ok(c)
}

// ---------- Subprojetos ----------
pub fn list() -> R<Value> {
    let mut v: Vec<String> = match std::fs::read_dir(crate::storage::paths::trees_dir()) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().map_or(false, |x| x == "sqlite"))
            .filter_map(|p| p.file_stem().map(|n| n.to_string_lossy().to_string()))
            .collect(),
        Err(_) => vec![],
    };
    v.sort();
    Ok(json!({ "trees": v }))
}

pub fn create(name: &str) -> R<Value> {
    if file(name)?.exists() {
        return Err("Já existe um subprojeto com esse nome.".into());
    }
    open(name, true)?;
    Ok(json!({ "name": name.trim() }))
}

pub fn delete(name: &str) -> R<Value> {
    let f = file(name)?;
    if !f.exists() {
        return Err("Esse subprojeto não existe.".into());
    }
    // Fechar a conexão antes de remover o banco; o próprio SQLite administra WAL/SHM.
    drop(open(name, false)?);
    std::fs::remove_file(&f).map_err(s)?;
    Ok(json!({}))
}

pub fn rename(from: &str, to: &str) -> R<Value> {
    let (a, b) = (file(from)?, file(to)?);
    if !a.exists() {
        return Err("Esse subprojeto não existe.".into());
    }
    if b.exists() {
        return Err("Já existe um subprojeto com esse nome.".into());
    }
    {
        let c = open(from, false)?;
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(s)?;
        // Ao sair do escopo, a última conexão fecha e o SQLite gerencia os sidecars.
    }
    std::fs::rename(&a, &b).map_err(s)?;
    Ok(json!({ "name": to.trim() }))
}

// ---------- Ler / gravar o grafo ----------
pub fn load(name: &str) -> R<Value> {
    let c = open_read_only(name)?;
    let mut st = c
        .prepare(
            "SELECT id,name,path,node_type,emoji,parent_id,shape,x,y,w,h,color,idx,
                (SELECT COUNT(*) FROM tree_functions f WHERE f.node_id=tree_nodes.id),
                (SELECT COUNT(*) FROM tree_functions f WHERE f.node_id=tree_nodes.id AND f.status='missing'),
                link,status,percent,note
             FROM tree_nodes ORDER BY id",
        )
        .map_err(s)?;
    let mut nodes = st
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "name": r.get::<_, String>(1)?,
                "path": r.get::<_, Option<String>>(2)?,
                "node_type": r.get::<_, String>(3)?,
                "emoji": r.get::<_, Option<String>>(4)?,
                "parent_id": r.get::<_, Option<i64>>(5)?,
                "shape": r.get::<_, String>(6)?,
                "x": r.get::<_, f64>(7)?, "y": r.get::<_, f64>(8)?,
                "w": r.get::<_, f64>(9)?, "h": r.get::<_, f64>(10)?,
                "color": r.get::<_, String>(11)?,
                "idx": serde_json::from_str::<Value>(&r.get::<_, String>(12)?).unwrap_or_else(|_| json!([])),
                "fn_total": r.get::<_, i64>(13)?,
                "fn_missing": r.get::<_, i64>(14)?,
                "link": r.get::<_, Option<String>>(15)?,
                "status": r.get::<_, String>(16)?,
                "percent": r.get::<_, i64>(17)?,
                "note": r.get::<_, String>(18)?
            }))
        })
        .map_err(s)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(s)?;

    for n in nodes.iter_mut() {
        let id = n["id"].as_i64().unwrap_or(0);
        n["funcs"] = json!(funcs_text(&c, id)?);
    }

    let mut st = c
        .prepare("SELECT id,from_node_id,to_node_id,arrow_type,label,arrow_style,vector_magnitude,vector_direction,vector_sense FROM tree_arrows ORDER BY id")
        .map_err(s)?;
    let arrows = st
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "from_node_id": r.get::<_, i64>(1)?,
                "to_node_id": r.get::<_, i64>(2)?,
                "arrow_type": r.get::<_, String>(3)?,
                "label": r.get::<_, Option<String>>(4)?,
                "arrow_style": r.get::<_, String>(5)?,
                "vector_magnitude": r.get::<_, Option<f64>>(6)?,
                "vector_direction": r.get::<_, Option<f64>>(7)?,
                "vector_sense": r.get::<_, Option<String>>(8)?
            }))
        })
        .map_err(s)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(s)?;

    let meta = c
        .query_row("SELECT value FROM tree_meta WHERE key='meta'", [], |r| {
            r.get::<_, String>(0)
        })
        .ok()
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
        .unwrap_or_else(|| json!({}));

    Ok(json!({ "name": name.trim(), "nodes": nodes, "arrows": arrows, "meta": meta }))
}

/// Substitui o grafo inteiro numa transação. Nós que continuam existindo
/// mantêm as funções (tree_functions); nós removidos levam as suas junto (CASCADE).
pub fn save(name: &str, g: &Graph) -> R<Value> {
    let mut c = open(name, false)?;
    let tx = c.transaction().map_err(s)?;
    let keep: HashSet<i64> = g.nodes.iter().map(|n| n.id).collect();

    let old: Vec<i64> = {
        let mut st = tx.prepare("SELECT id FROM tree_nodes").map_err(s)?;
        let v = st
            .query_map([], |r| r.get(0))
            .map_err(s)?
            .collect::<Result<Vec<i64>, _>>()
            .map_err(s)?;
        v
    };
    for id in old {
        if !keep.contains(&id) {
            tx.execute("DELETE FROM tree_nodes WHERE id=?1", [id])
                .map_err(s)?;
            tx.execute("DELETE FROM tree_meta WHERE key=?1", [fn_order_key(id)])
                .map_err(s)?;
        }
    }
    tx.execute("DELETE FROM tree_arrows", []).map_err(s)?;

    for n in &g.nodes {
        let path = n.path.as_deref().filter(|p| !p.is_empty());
        let kind = if n.node_type == "directory" {
            "directory"
        } else {
            "file"
        };
        let shape = if n.shape.is_empty() {
            "Archives"
        } else {
            n.shape.as_str()
        };
        let idx_values: Vec<String> = n.idx.iter().take(5).cloned().collect();
        let idx = serde_json::to_string(&idx_values).unwrap_or_else(|_| "[]".into());
        let link = n.link.as_deref().filter(|l| !l.is_empty());
        let status = if n.status.trim() == "concluido" {
            "concluido"
        } else {
            "em andamento"
        };
        let percent = n.percent.clamp(0, 100);
        tx.execute(
            "INSERT INTO tree_nodes(id,name,path,node_type,emoji,parent_id,shape,x,y,w,h,color,idx,link,status,percent,note)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, path=excluded.path,
               node_type=excluded.node_type, emoji=excluded.emoji, parent_id=excluded.parent_id,
               shape=excluded.shape, x=excluded.x, y=excluded.y, w=excluded.w, h=excluded.h,
               color=excluded.color, idx=excluded.idx, link=excluded.link,
               status=excluded.status, percent=excluded.percent, note=excluded.note",
            params![n.id, n.name, path, kind, n.emoji, n.parent_id, shape, n.x, n.y, n.w, n.h, n.color, idx, link, status, percent, n.note],
        )
        .map_err(|e| {
            let m = e.to_string();
            if m.contains("tree_nodes.path") { "Dois itens têm o mesmo local e nome de arquivo.".to_string() } else { m }
        })?;
        if let Some(text) = &n.funcs {
            replace_functions(&tx, n.id, text, lang_of(&n.name))?;
        }
    }

    let mut total_arrows = 0usize;
    for a in &g.arrows {
        if !keep.contains(&a.from_node_id) || !keep.contains(&a.to_node_id) {
            continue;
        }
        let t = if ARROWS.contains(&a.arrow_type.as_str()) {
            a.arrow_type.as_str()
        } else {
            "depends_on"
        };
        if a.from_node_id == a.to_node_id {
            continue;
        }
        // Coexistência é uma relação simétrica: armazenamos sempre o menor ID
        // como origem para impedir duplicatas A↔B / B↔A.
        let (from, to) = if matches!(t, "coexists" | "sibling") && a.from_node_id > a.to_node_id {
            (a.to_node_id, a.from_node_id)
        } else {
            (a.from_node_id, a.to_node_id)
        };
        total_arrows += tx
            .execute(
                "INSERT OR IGNORE INTO tree_arrows(id,from_node_id,to_node_id,arrow_type,label,arrow_style,vector_magnitude,vector_direction,vector_sense)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    a.id, from, to, t, a.label,
                    if ["directed","bidirectional","sibling"].contains(&a.arrow_style.as_str()) {
                        a.arrow_style.as_str()
                    } else if t == "sibling" {
                        "sibling"
                    } else if t == "coexists" {
                        "bidirectional"
                    } else {
                        "directed"
                    },
                    a.vector_magnitude, a.vector_direction, a.vector_sense
                ],
            )
            .map_err(s)?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO tree_meta(key,value) VALUES('meta',?1)",
        [g.meta.to_string()],
    )
    .map_err(s)?;
    tx.commit().map_err(s)?;
    Ok(json!({ "nodes": g.nodes.len(), "arrows": total_arrows }))
}

// ---------- Funções declaradas (layer Text) ----------
struct Decl {
    name: String,
    signature: String,
    summary: String,
    missing: bool,
}

fn lang_of(file: &str) -> &'static str {
    match file
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "rs" => "Rust",
        "c" | "h" => "C",
        "cpp" | "cc" | "hpp" | "cxx" => "C++",
        "glsl" | "vert" | "frag" | "comp" => "GLSL",
        "py" => "Python",
        "js" | "mjs" => "JavaScript",
        "ts" => "TypeScript",
        "java" => "Java",
        "go" => "Go",
        _ => "other",
    }
}

/// Lê uma linha da layer Text: "[✗ ]assinatura[ — resumo]"
fn parse_decl(line: &str) -> Option<Decl> {
    let mut t = line.trim();
    let mut missing = false;
    for mark in ["✗", "✘", "❌"] {
        if let Some(rest) = t.strip_prefix(mark) {
            t = rest.trim_start();
            missing = true;
        }
    }
    t = t
        .trim_start_matches(|c: char| c == '-' || c == '*' || c == '•')
        .trim_start();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &t[digits..];
        if rest.starts_with(". ") || rest.starts_with(") ") {
            t = rest[2..].trim_start();
        }
    }
    let t = t.trim_matches('`').trim();
    if t.is_empty() || t.starts_with("```") {
        return None;
    }
    let (left, right) = match t
        .split_once(" — ")
        .or_else(|| t.split_once(" - "))
        .or_else(|| t.split_once(" -- "))
    {
        Some((l, r)) => (l.trim(), r.trim()),
        None => (t, ""),
    };
    let head = left.split('(').next().unwrap_or(left).trim();
    let token = head
        .rsplit(|c: char| c.is_whitespace())
        .next()
        .unwrap_or("");
    let name = token
        .trim_matches(|c: char| c == '*' || c == '&' || c == '`')
        .split('<')
        .next()
        .unwrap_or("")
        .to_string();
    if name.is_empty()
        || name.chars().count() > 80
        || !name.chars().any(|c| c.is_alphanumeric())
        || name.ends_with(|c: char| matches!(c, '.' | ':' | ',' | '!' | '?' | ';'))
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '~' | '$'))
    {
        return None;
    }
    Some(Decl {
        name,
        signature: left.to_string(),
        summary: right.to_string(),
        missing,
    })
}

fn fn_order_key(node_id: i64) -> String {
    format!("fn_order:{node_id}")
}

fn load_fn_order(c: &Connection, node_id: i64) -> Vec<String> {
    c.query_row(
        "SELECT value FROM tree_meta WHERE key=?1",
        [fn_order_key(node_id)],
        |r| r.get::<_, String>(0),
    )
    .ok()
    .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
    .unwrap_or_default()
}

fn save_fn_order(tx: &Transaction, node_id: i64, order: &[String]) -> R<()> {
    let key = fn_order_key(node_id);
    if order.is_empty() {
        tx.execute("DELETE FROM tree_meta WHERE key=?1", [key])
            .map_err(s)?;
    } else {
        let json = serde_json::to_string(order).unwrap_or_else(|_| "[]".into());
        tx.execute(
            "INSERT OR REPLACE INTO tree_meta(key,value) VALUES(?1,?2)",
            params![key, json],
        )
        .map_err(s)?;
    }
    Ok(())
}

fn is_explicit_no_functions_marker(line: &str) -> bool {
    let cleaned = line.trim().trim_matches('`').trim().to_lowercase();
    matches!(
        cleaned.as_str(),
        "(nenhuma função)"
            | "(nenhuma funcao)"
            | "nenhuma função"
            | "nenhuma funcao"
            | "(nenhuma função)."
            | "(nenhuma funcao)."
    )
}

/// Separa parsing e validação da resposta da IA antes de alterar o banco.
/// Só retorna lista vazia quando há confirmação explícita de "(nenhuma função)".
fn parse_analysis_response(answer: &str) -> R<Vec<Decl>> {
    let trimmed = answer.trim();
    if trimmed.is_empty() {
        return Err("A IA retornou uma resposta vazia; funções anteriores preservadas.".into());
    }
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut saw_no_functions = false;
    for line in trimmed.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if is_explicit_no_functions_marker(t) {
            saw_no_functions = true;
            continue;
        }
        if let Some(decl) = parse_decl(t) {
            let looks_like_signature = decl.signature.contains('(')
                || (!decl.summary.is_empty() && decl.signature.split_whitespace().count() <= 6);
            if !looks_like_signature {
                continue;
            }
            if seen.insert(decl.name.clone()) {
                found.push(decl);
                if found.len() >= 200 {
                    break;
                }
            }
        }
    }
    if found.is_empty() && !saw_no_functions {
        return Err(
            "Resposta da IA sem declarações reconhecíveis nem '(nenhuma função)'; funções anteriores preservadas."
                .into(),
        );
    }
    Ok(found)
}

/// Monta o texto da layer Text a partir da tabela tree_functions respeitando a ordem da layer Text.
fn funcs_text(c: &Connection, node_id: i64) -> R<String> {
    let mut st = c
        .prepare(
            "SELECT name,signature,summary,status FROM tree_functions WHERE node_id=?1 ORDER BY id",
        )
        .map_err(s)?;
    let rows = st
        .query_map([node_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(s)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(s)?;

    let order = load_fn_order(c, node_id);
    let rank: HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(i, name)| (name.as_str(), i))
        .collect();
    let mut indexed: Vec<(
        usize,
        usize,
        (String, Option<String>, Option<String>, String),
    )> = rows
        .into_iter()
        .enumerate()
        .map(|(seq, row)| {
            let pos = rank.get(row.0.as_str()).copied().unwrap_or(usize::MAX);
            (pos, seq, row)
        })
        .collect();
    indexed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let lines: Vec<String> = indexed
        .into_iter()
        .map(|(_, _, (name, sig, sum, status))| {
            let mut line = String::new();
            if status == "missing" {
                line.push_str("✗ ");
            }
            line.push_str(
                sig.filter(|x| !x.trim().is_empty())
                    .as_deref()
                    .unwrap_or(&name),
            );
            if let Some(sm) = sum.filter(|x| !x.trim().is_empty()) {
                line.push_str(" — ");
                line.push_str(&sm);
            }
            line
        })
        .collect();
    Ok(lines.join("\n"))
}

/// A layer Text vira linhas em tree_functions (o texto é a fonte da verdade).
fn replace_functions(tx: &Transaction, node_id: i64, text: &str, lang: &str) -> R<()> {
    tx.execute("DELETE FROM tree_functions WHERE node_id=?1", [node_id])
        .map_err(s)?;
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    for d in text.lines().filter_map(parse_decl).take(300) {
        if !seen.insert(d.name.clone()) {
            continue;
        }
        order.push(d.name.clone());
        tx.execute(
            "INSERT OR IGNORE INTO tree_functions(node_id,name,signature,language,status,summary)
             VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                node_id,
                d.name,
                d.signature,
                lang,
                if d.missing { "missing" } else { "exists" },
                d.summary
            ],
        )
        .map_err(s)?;
    }
    save_fn_order(tx, node_id, &order)?;
    Ok(())
}

/// Resposta da IA (lista de declarações) -> banco. As funções "✗ falta" planejadas
/// continuam; as que existem são trocadas somente após validar a resposta da IA,
/// preservando a ordem da layer Text sem depender do ID SQLite.
pub fn apply_analysis(name: &str, node_id: i64, answer: &str) -> R<Value> {
    let found = parse_analysis_response(answer)?;
    let mut c = open(name, false)?;
    let tx = c.transaction().map_err(s)?;
    let file: String = tx
        .query_row("SELECT name FROM tree_nodes WHERE id=?1", [node_id], |r| {
            r.get(0)
        })
        .map_err(|_| "Item não encontrado no banco (a árvore foi salva?).".to_string())?;
    let lang = lang_of(&file);

    let mut previous_order = load_fn_order(&tx, node_id);
    if previous_order.is_empty() {
        let mut st = tx
            .prepare("SELECT name FROM tree_functions WHERE node_id=?1 ORDER BY id")
            .map_err(s)?;
        previous_order = st
            .query_map([node_id], |r| r.get::<_, String>(0))
            .map_err(s)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(s)?;
    }
    let missing_names: HashSet<String> = {
        let mut st = tx
            .prepare("SELECT name FROM tree_functions WHERE node_id=?1 AND status='missing'")
            .map_err(s)?;
        let collected = st
            .query_map([node_id], |r| r.get::<_, String>(0))
            .map_err(s)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(s)?;
        collected.into_iter().collect()
    };

    tx.execute(
        "DELETE FROM tree_functions WHERE node_id=?1 AND status='exists'",
        [node_id],
    )
    .map_err(s)?;
    for d in &found {
        tx.execute(
            "INSERT INTO tree_functions(node_id,name,signature,language,status,summary)
             VALUES(?1,?2,?3,?4,'exists',?5)
             ON CONFLICT(node_id,name) DO UPDATE SET signature=excluded.signature,
               language=excluded.language, status='exists', summary=excluded.summary",
            params![node_id, d.name, d.signature, lang, d.summary],
        )
        .map_err(s)?;
    }

    let found_names: HashSet<&str> = found.iter().map(|d| d.name.as_str()).collect();
    let mut next_order = Vec::new();
    let mut placed = HashSet::new();
    for old_name in previous_order {
        if (found_names.contains(old_name.as_str()) || missing_names.contains(&old_name))
            && placed.insert(old_name.clone())
        {
            next_order.push(old_name);
        }
    }
    for d in &found {
        if placed.insert(d.name.clone()) {
            next_order.push(d.name.clone());
        }
    }
    save_fn_order(&tx, node_id, &next_order)?;

    let (done, missing): (i64, i64) = tx
        .query_row(
            "SELECT COALESCE(SUM(status='exists'),0), COALESCE(SUM(status='missing'),0)
             FROM tree_functions WHERE node_id=?1",
            [node_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(s)?;
    if missing > 0 {
        let pct = done * 100 / (done + missing);
        let st = if pct >= 100 {
            "concluido"
        } else {
            "em andamento"
        };
        tx.execute(
            "UPDATE tree_nodes SET percent=?1, status=?2 WHERE id=?3",
            params![pct, st, node_id],
        )
        .map_err(s)?;
    }
    let (percent, status): (i64, String) = tx
        .query_row(
            "SELECT percent,status FROM tree_nodes WHERE id=?1",
            [node_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(s)?;
    let funcs = funcs_text(&tx, node_id)?;
    tx.commit().map_err(s)?;
    Ok(json!({ "funcs": funcs, "count": found.len(), "percent": percent, "status": status }))
}

// ---------- Varredura de pasta ----------
fn emoji(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "📁";
    }
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "rs" => "🦀",
        "txt" | "md" => "📝",
        "png" | "jpg" | "jpeg" | "gif" => "🖼️",
        "spv" | "glsl" | "vert" | "frag" => "🎨",
        "bin" | "so" | "rlib" => "⚙️",
        "toml" | "lock" => "📦",
        "sqlite" | "sqlite3" | "db" => "🗃️",
        "ttf" | "otf" => "🔤",
        "gltf" | "glb" | "fbx" | "obj" => "🧊",
        "log" => "📋",
        _ => "📄",
    }
}

/// Numeração § (Indice1..5): arquivo = posição; pasta = posição + ".0".
///   § 001 build.rs · § 002.0 Creator/ · § 002.1.0 Creator/GLTF/ · § 002.1.1 Creator/GLTF/Cargo.toml
/// O 1º nível tem 3 dígitos (001); os seguintes, só o número. A raiz varrida é § 000.0.
fn walk(
    tx: &Transaction,
    p: &Path,
    parent: Option<i64>,
    depth: usize,
    _pos: usize,
    _prefix: &[String],
    leaf: &mut f64,
    cnt: &mut usize,
) -> R<(i64, f64)> {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| p.to_string_lossy().to_string());
    let dir = p.is_dir();
    let path = p.to_string_lossy().to_string();
    *cnt += 1;

    let found: Option<i64> = tx
        .query_row("SELECT id FROM tree_nodes WHERE path=?1", [&path], |r| {
            r.get(0)
        })
        .ok();
    let (shape, h) = if !dir {
        ("Archives", 105.0)
    } else if depth == 0 {
        ("Folder", 206.0)
    } else {
        ("Folder-Sub-Project", 206.0)
    };
    let id = match found {
        Some(i) => {
            tx.execute(
                "UPDATE tree_nodes SET parent_id=?1 WHERE id=?2",
                params![parent, i],
            )
            .map_err(s)?;
            i
        }
        None => {
            tx.execute(
                "INSERT INTO tree_nodes(name,path,node_type,emoji,parent_id,shape,x,y,w,h)
                 VALUES(?1,?2,?3,?4,?5,?6,0,?7,220,?8)",
                params![
                    name,
                    path,
                    if dir { "directory" } else { "file" },
                    emoji(&name, dir),
                    parent,
                    shape,
                    depth as f64 * 320.0,
                    h
                ],
            )
            .map_err(s)?;
            tx.last_insert_rowid()
        }
    };
    if let Some(pid) = parent {
        tx.execute(
            "INSERT OR IGNORE INTO tree_arrows(from_node_id,to_node_id,arrow_type) VALUES(?1,?2,'contains')",
            params![pid, id],
        )
        .map_err(s)?;
    }

    let mut xs: Vec<f64> = vec![];
    if dir {
        let mut kids: Vec<PathBuf> = std::fs::read_dir(p)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter(|e| !e.file_type().map(|t| t.is_symlink()).unwrap_or(false))
                    .map(|e| e.path())
                    .collect()
            })
            .unwrap_or_default();
        kids.sort_by_key(|k| {
            k.file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        });
        let mut next_pos = 0usize;
        for k in kids {
            if *cnt >= MAX_NODES {
                break;
            }
            let n = k
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if IGNORE.contains(&n.as_str()) {
                continue;
            }
            next_pos += 1;
            xs.push(walk(tx, &k, Some(id), depth + 1, next_pos, &[], leaf, cnt)?.1);
        }
    }
    // Layout automático: folhas lado a lado, pai centralizado sobre os filhos
    let x = if xs.is_empty() {
        let v = *leaf * 260.0;
        *leaf += 1.0;
        v
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    };
    if found.is_none() {
        tx.execute("UPDATE tree_nodes SET x=?1 WHERE id=?2", params![x, id])
            .map_err(s)?;
    }
    Ok((id, x))
}

pub fn scan(name: &str, root: &Path) -> R<Value> {
    let mut c = open(name, false)?;
    let tx = c.transaction().map_err(s)?;
    let (mut leaf, mut cnt) = (0.0f64, 0usize);
    walk(&tx, root, None, 0, 0, &[], &mut leaf, &mut cnt)?;
    tx.commit().map_err(s)?;
    Ok(json!({ "nodes": cnt, "arrows": cnt.saturating_sub(1) }))
}

/// Lista de "declaração" que o Grifo entrega ao modelo:
///   [local]  [ suas funções ]
///   § 002.1.1 : 📄 Creator/GLTF/Cargo.toml  [função_a, função_b(falta)]
fn build_manifest(name: &str) -> R<Built> {
    let c = open_read_only(name)?;
    type Row = (
        i64,
        String,
        Option<String>,
        String,
        Option<String>,
        String,
        Option<String>,
        String,
        i64,
        String,
    );
    let rows: Vec<Row> = {
        let mut st = c
            .prepare(
                "SELECT id,name,path,node_type,emoji,idx,link,status,percent,note FROM tree_nodes",
            )
            .map_err(s)?;
        let v = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                ))
            })
            .map_err(s)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(s)?;
        v
    };
    // A raiz é a pasta com o caminho mais curto
    let root: Option<String> = rows
        .iter()
        .filter(|r| r.3 == "directory")
        .filter_map(|r| r.2.clone())
        .min_by_key(|p| p.len());

    let mut entries: Vec<(Vec<u32>, String)> = vec![];
    let (mut files, mut dirs, mut pct_sum, mut pct_n) = (0usize, 0usize, 0i64, 0i64);
    let mut links: Vec<String> = vec![];
    for r in &rows {
        if r.3 == "directory" {
            dirs += 1;
        } else {
            files += 1;
            pct_sum += r.8;
            pct_n += 1;
        }
        if let Some(l) = r.6.as_deref().filter(|l| !l.is_empty()) {
            links.push(l.to_string());
        }
        let code: Vec<String> = serde_json::from_str::<Vec<String>>(&r.5)
            .unwrap_or_default()
            .into_iter()
            .filter(|x| !x.trim().is_empty())
            .collect();
        let key: Vec<u32> = code.iter().map(|x| x.parse().unwrap_or(0)).collect();
        let code_txt = if code.is_empty() {
            "(sem §)".to_string()
        } else {
            code.join(".")
        };

        let mut label = match (&r.2, &root) {
            (Some(p), Some(root)) => {
                let rel = p
                    .strip_prefix(root.as_str())
                    .unwrap_or(p)
                    .trim_start_matches('/');
                if rel.is_empty() {
                    ".".to_string()
                } else {
                    rel.to_string()
                }
            }
            _ => r.1.clone(),
        };
        if r.3 == "directory" && !label.ends_with('/') {
            label.push('/');
        }
        let icon = r.4.clone().filter(|e| !e.is_empty()).unwrap_or_else(|| {
            if r.3 == "directory" {
                "📁".into()
            } else {
                "📄".into()
            }
        });

        let funcs: Vec<String> = {
            let mut st = c
                .prepare("SELECT name,status FROM tree_functions WHERE node_id=?1 ORDER BY name")
                .map_err(s)?;
            let v = st
                .query_map([r.0], |f| {
                    let (n, status): (String, String) = (f.get(0)?, f.get(1)?);
                    Ok(if status == "missing" {
                        format!("{}(falta)", n)
                    } else {
                        n
                    })
                })
                .map_err(s)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(s)?;
            v
        };
        let funcs_txt = if funcs.is_empty() {
            "—".to_string()
        } else {
            funcs.join(", ")
        };
        let link_txt =
            r.6.as_deref()
                .filter(|l| !l.is_empty())
                .map(|l| format!("  → subprojeto \"{}\"", l))
                .unwrap_or_default();
        let state = if r.7 == "concluido" {
            "concluído"
        } else {
            "em andamento"
        };
        let note_txt: String =
            r.9.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(140)
                .collect();
        let note_txt = if note_txt.is_empty() {
            String::new()
        } else {
            format!(" — {}", note_txt)
        };
        entries.push((
            key,
            format!(
                "§ {} : {} {}{} | {} | {}% | [{}]{}",
                code_txt, icon, label, note_txt, state, r.8, funcs_txt, link_txt
            ),
        ));
    }
    entries.sort_by(|a, b| match (a.0.is_empty(), b.0.is_empty()) {
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => a.0.cmp(&b.0),
    });
    let mut text = String::from("# § código lógico (opcional) : local/arquivo | estado | % concluído | [funções; (falta) = ainda não existe]\n");
    for (_, line) in &entries {
        text.push_str(line);
        text.push('\n');
    }
    let (fn_done, fn_missing): (i64, i64) = c
        .query_row(
            "SELECT COALESCE(SUM(status='exists'),0), COALESCE(SUM(status='missing'),0) FROM tree_functions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(s)?;
    Ok(Built {
        text,
        count: entries.len(),
        files,
        dirs,
        fn_done,
        fn_missing,
        pct_sum,
        pct_n,
        links,
    })
}

pub fn manifest(name: &str) -> R<Value> {
    let b = build_manifest(name)?;
    let project = project_key(name);
    let mut text = b.text;
    if let Ok(catalog) = crate::indices::manifest(&project) {
        if catalog.lines().count() > 2 {
            text.push_str("\n# Catálogo independente de índices lógicos §\n");
            text.push_str(&catalog);
        }
    }
    Ok(json!({ "manifest": text, "count": b.count }))
}

// ---------- SendSqlite: prompt de contexto para a IA ----------
struct Built {
    text: String,
    count: usize,
    files: usize,
    dirs: usize,
    fn_done: i64,
    fn_missing: i64,
    pct_sum: i64,
    pct_n: i64,
    links: Vec<String>,
}

const PROMPT_INTRO: &str = r#"Estou implementando uma nova função no meu projeto e preciso da sua ajuda.
Abaixo está o contexto dos arquivos locais, das funções que JÁ estão implementadas e da porcentagem de conclusão de cada arquivo. Use esse contexto para descobrir o que ainda falta implementar para essa nova função."#;

const PROMPT_HOW_TO_READ: &str = r#"## Como ler o mapa
Cada linha descreve um arquivo ou pasta:
§ código lógico : ícone local/arquivo — descrição | estado | % concluído | [funções]
- § código é um endereço lógico opcional que identifica uma divisão do projeto. Não é caminho físico e não é calculado automaticamente pela posição do nó na árvore.
- Os componentes numéricos separados por ponto permitem até cinco níveis operacionais. Dois ou três costumam bastar; níveis adicionais são opcionais.
- Um mesmo índice lógico pode estar associado a vários arquivos e nós. Um nó também pode existir sem índice.
- O sufixo .0 pode identificar um conjunto, mas não exige uma pasta física correspondente.
- A hierarquia visual vem de parent_id e das relações contains; relações funcionais devem ser explícitas (calls, depends_on, coexists etc.). Ser irmão na árvore não prova dependência.
- O caminho mostrado vem do campo físico path; nunca o deduza a partir do índice.
- A descrição informa para que serve o arquivo ou a pasta.
- [funções] lista as funções existentes. Uma função marcada com (falta) foi planejada, mas ainda não existe.
- estado e percentual mostram o andamento do arquivo.
- → subprojeto "X" indica que o nó tem um mapa próprio, incluído mais abaixo."#;

const PROMPT_EXPECT: &str = r#"## O que eu espero de você
1. Compare o objetivo com o mapa e diga o que JÁ existe e pode ser reaproveitado.
2. Liste o que FALTA: arquivos novos (com o local e o § sugerido) e funções novas (assinatura + o que fazem).
3. Proponha a ordem de implementação, começando pelo que destrava o resto.
4. Se faltar informação, pergunte antes de supor. Não invente arquivos ou funções que não estão no mapa sem avisar que são sugestões.
5. Por enquanto entregue só o plano, sem o código completo. Eu peço o código arquivo por arquivo depois."#;

const PROMPT_MAX_CHARS: usize = 30_000;

/// Corta o mapa se ele passar do orçamento de caracteres (modelos pequenos têm contexto curto).
fn clip(text: &str, budget: &mut usize) -> String {
    if text.len() <= *budget {
        *budget -= text.len();
        return text.to_string();
    }
    let mut out = String::new();
    let mut omitted = 0usize;
    for line in text.lines() {
        if out.len() + line.len() + 1 <= *budget {
            out.push_str(line);
            out.push('\n');
        } else {
            omitted += 1;
        }
    }
    *budget = 0;
    out.push_str(&format!(
        "… ({} linhas omitidas por limite de tamanho)\n",
        omitted
    ));
    out
}

/// Identidade do workspace compartilhada pelos mapas visuais do mesmo projeto.
fn project_key(name: &str) -> String {
    let Ok(c) = open_read_only(name) else {
        return name.trim().to_string();
    };
    let raw = c
        .query_row("SELECT value FROM tree_meta WHERE key='meta'", [], |r| {
            r.get::<_, String>(0)
        })
        .ok();
    let meta = raw
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
        .unwrap_or_else(|| json!({}));
    meta["project"]
        .as_str()
        .or(meta["parent"].as_str())
        .unwrap_or(name)
        .to_string()
}

/// Monta o prompt que a IA recebe: contexto da árvore (+ subprojetos) e o objetivo.
pub fn prompt(name: &str, goal: &str, with_sub: bool) -> R<Value> {
    let main = build_manifest(name)?;
    let mut queue: Vec<(String, usize)> = main.links.iter().map(|l| (l.clone(), 1)).collect();
    let mut sections: Vec<(String, Built)> = vec![(name.trim().to_string(), main)];
    if with_sub {
        let mut seen: HashSet<String> = HashSet::new();
        seen.insert(name.trim().to_string());
        let mut i = 0;
        while i < queue.len() && sections.len() < 20 {
            let (sub, depth) = queue[i].clone();
            i += 1;
            if depth > 5 || !seen.insert(sub.clone()) {
                continue;
            }
            if let Ok(b) = build_manifest(&sub) {
                for l in &b.links {
                    queue.push((l.clone(), depth + 1));
                }
                sections.push((sub, b));
            }
        }
    }

    let files: usize = sections.iter().map(|x| x.1.files).sum();
    let dirs: usize = sections.iter().map(|x| x.1.dirs).sum();
    let done: i64 = sections.iter().map(|x| x.1.fn_done).sum();
    let missing: i64 = sections.iter().map(|x| x.1.fn_missing).sum();
    let (pct_sum, pct_n): (i64, i64) = (
        sections.iter().map(|x| x.1.pct_sum).sum(),
        sections.iter().map(|x| x.1.pct_n).sum(),
    );
    let progress = if done + missing > 0 {
        done * 100 / (done + missing)
    } else if pct_n > 0 {
        pct_sum / pct_n
    } else {
        0
    };

    let mut p = format!(
        "# Contexto do projeto \"{}\"\n\n{}\n\n{}\n\n## Mapa do projeto\n",
        name.trim(),
        PROMPT_INTRO,
        PROMPT_HOW_TO_READ
    );
    let project = project_key(name);
    if let Ok(catalog) = crate::indices::manifest(&project) {
        if catalog.lines().count() > 2 {
            p.push_str("\n## Catálogo independente de índices lógicos §\n");
            let excerpt: String = catalog.chars().take(12_000).collect();
            p.push_str(&excerpt);
            if catalog.chars().count() > 12_000 {
                p.push_str("\n… catálogo truncado pelo limite de contexto.");
            }
            p.push('\n');
        }
    }
    let mut budget = PROMPT_MAX_CHARS;
    for (i, (sub_name, b)) in sections.iter().enumerate() {
        let title = if i == 0 {
            format!("Projeto \"{}\"", sub_name)
        } else {
            format!("Subprojeto \"{}\"", sub_name)
        };
        p.push_str(&format!(
            "\n### {}\n```\n{}```\n",
            title,
            clip(&b.text, &mut budget)
        ));
    }
    p.push_str(&format!(
        "\nResumo: {} arquivos, {} pastas, {} funções existentes, {} funções que faltam. Progresso geral estimado: {}%.\n\n",
        files, dirs, done, missing, progress
    ));
    let goal = goal.trim();
    p.push_str("## Meu objetivo\n");
    p.push_str(if goal.is_empty() {
        "Avaliar o estado atual do projeto e dizer o que falta para concluí-lo."
    } else {
        goal
    });
    p.push_str("\n\n");
    p.push_str(PROMPT_EXPECT);
    p.push('\n');

    let names: Vec<String> = sections.iter().map(|x| x.0.clone()).collect();
    Ok(json!({ "prompt": p, "chars": p.len(), "trees": names, "progress": progress }))
}

// ---------- Funções registradas de um arquivo ----------
pub fn functions(name: &str, q: &str) -> R<Value> {
    let c = open_read_only(name)?;
    let mut st = c
        .prepare(
            "SELECT f.node_id,f.name,f.signature,f.language,f.status
             FROM tree_functions f JOIN tree_nodes n ON n.id=f.node_id
             WHERE n.path=?1 OR n.name=?1 OR n.path LIKE '%/' || ?1
             ORDER BY f.name",
        )
        .map_err(s)?;
    let rows = st
        .query_map([q], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .map_err(s)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(s)?;
    let mut order_cache: HashMap<i64, HashMap<String, usize>> = HashMap::new();
    let mut list = Vec::with_capacity(rows.len());
    for (node_id, fn_name, signature, language, status) in rows {
        let ranks = order_cache.entry(node_id).or_insert_with(|| {
            load_fn_order(&c, node_id)
                .into_iter()
                .enumerate()
                .map(|(i, k)| (k, i + 1))
                .collect()
        });
        let position = ranks.get(&fn_name).copied();
        list.push(json!({
            "node_id": node_id,
            "position": position,
            "name": fn_name,
            "signature": signature,
            "language": language,
            "status": status
        }));
    }
    Ok(json!({ "functions": list }))
}

fn canonical_tree_file(root: &Path, stored: &str) -> Option<PathBuf> {
    let p = Path::new(stored);
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    };
    joined.canonicalize().ok().filter(|p| p.starts_with(root))
}

/// Consulta somente leitura de nós, funções e setas nas árvores v1 válidas para um arquivo do workspace.
/// Árvores com versão desconhecida ou ilegíveis são ignoradas sem modificação.
pub fn impact_for_file(root: &Path, changed_abs: &Path) -> Vec<Value> {
    let Ok(entries) = std::fs::read_dir(crate::storage::paths::trees_dir()) else {
        return Vec::new();
    };
    let mut tree_names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) == Some(crate::storage::paths::TREE_EXTENSION)
        {
            if let Some(name) = path.file_stem().and_then(|x| x.to_str()) {
                tree_names.push(name.to_string());
            }
        }
    }
    tree_names.sort();

    let mut linked = Vec::new();
    for tree_name in tree_names {
        let Ok(tree) = open_read_only(&tree_name) else {
            continue;
        };
        let Ok(mut nodes) = tree.prepare(
            "SELECT id,name,path,node_type FROM tree_nodes WHERE path IS NOT NULL AND path<>''",
        ) else {
            continue;
        };
        let Ok(node_rows) = nodes.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        }) else {
            continue;
        };
        for node in node_rows.flatten() {
            if canonical_tree_file(root, &node.2).as_deref() != Some(changed_abs) {
                continue;
            }
            let mut fns = Vec::new();
            if let Ok(mut fs) = tree.prepare(
                "SELECT name,signature,summary,status FROM tree_functions WHERE node_id=?1 ORDER BY name",
            ) {
                if let Ok(rows) = fs.query_map([node.0], |r| {
                    Ok(json!({
                        "name": r.get::<_, String>(0)?,
                        "signature": r.get::<_, Option<String>>(1)?,
                        "summary": r.get::<_, Option<String>>(2)?,
                        "status": r.get::<_, String>(3)?
                    }))
                }) {
                    fns = rows.flatten().collect();
                }
            }
            let mut incoming = Vec::new();
            let mut outgoing = Vec::new();
            if let Ok(mut rel) = tree.prepare(
                "SELECT from_node_id,to_node_id,arrow_type,label FROM tree_arrows WHERE from_node_id=?1 OR to_node_id=?1",
            ) {
                if let Ok(rows) = rel.query_map([node.0], |r| {
                    Ok(json!({
                        "from": r.get::<_, i64>(0)?,
                        "to": r.get::<_, i64>(1)?,
                        "type": r.get::<_, String>(2)?,
                        "label": r.get::<_, Option<String>>(3)?
                    }))
                }) {
                    for relation in rows.flatten() {
                        if relation["from"].as_i64() == Some(node.0) {
                            outgoing.push(relation);
                        } else {
                            incoming.push(relation);
                        }
                    }
                }
            }
            linked.push(json!({
                "tree": tree_name,
                "node_id": node.0,
                "name": node.1,
                "path": node.2,
                "node_type": node.3,
                "functions": fns,
                "incoming": incoming,
                "outgoing": outgoing
            }));
        }
    }
    linked
}

#[cfg(test)]
mod schema_tests {
    use super::*;

    #[test]
    fn creates_versioned_tree_with_vector_arrow_fields() {
        let _dir = crate::storage::paths::TestDataDir::new("tree-schema");
        create("Projeto").unwrap();
        let conn = open("Projeto", false).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let columns: Vec<String> = {
            let mut stmt = conn.prepare("PRAGMA table_info(tree_arrows)").unwrap();
            stmt.query_map([], |r| r.get(1))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        for name in [
            "arrow_style",
            "vector_magnitude",
            "vector_direction",
            "vector_sense",
        ] {
            assert!(columns.iter().any(|column| column == name));
        }
        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn refuses_unknown_tree_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("tree-unknown");
        let path = file("Antiga").unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE preserve_me(value TEXT NOT NULL); INSERT INTO preserve_me VALUES('keep');").unwrap();
        drop(conn);
        assert!(open("Antiga", false).is_err());
        let conn = Connection::open(path).unwrap();
        let value: String = conn
            .query_row("SELECT value FROM preserve_me", [], |r| r.get(0))
            .unwrap();
        assert_eq!(value, "keep");
    }

    #[test]
    fn apply_analysis_preserves_existing_functions_on_invalid_or_empty_response() {
        let _dir = crate::storage::paths::TestDataDir::new("tree-analysis-guard");
        create("Projeto").unwrap();
        let g = Graph {
            nodes: vec![NodeIn {
                id: 1,
                name: "lib.rs".into(),
                path: Some("src/lib.rs".into()),
                node_type: "file".into(),
                shape: "Archives".into(),
                funcs: Some("fn alpha() — primeira\n✗ fn planned() — pendente".into()),
                ..Default::default()
            }],
            arrows: vec![],
            meta: json!({}),
        };
        save("Projeto", &g).unwrap();

        assert!(apply_analysis("Projeto", 1, "").is_err());
        assert!(apply_analysis("Projeto", 1, "Desculpe, ocorreu um erro no servidor.").is_err());
        assert!(apply_analysis("Projeto", 1, "Erro ao processar arquivo").is_err());

        let loaded = load("Projeto").unwrap();
        assert_eq!(
            loaded["nodes"][0]["funcs"].as_str().unwrap(),
            "fn alpha() — primeira\n✗ fn planned() — pendente"
        );

        let cleared = apply_analysis("Projeto", 1, "(nenhuma função)").unwrap();
        assert_eq!(cleared["count"], 0);
        assert_eq!(
            cleared["funcs"].as_str().unwrap(),
            "✗ fn planned() — pendente"
        );
    }

    #[test]
    fn funcs_text_preserves_text_layer_order_independently_of_sqlite_ids() {
        let _dir = crate::storage::paths::TestDataDir::new("tree-text-order");
        create("Projeto").unwrap();
        let g = Graph {
            nodes: vec![NodeIn {
                id: 1,
                name: "lib.rs".into(),
                path: Some("src/lib.rs".into()),
                node_type: "file".into(),
                shape: "Archives".into(),
                funcs: Some(
                    "fn zeta() — primeira na layer\n✗ fn beta() — segunda na layer\nfn alpha() — terceira na layer"
                        .into(),
                ),
                ..Default::default()
            }],
            arrows: vec![],
            meta: json!({}),
        };
        save("Projeto", &g).unwrap();

        // Mesmo após apply_analysis apagar/reinserir rows 'exists' (gerando novos IDs maiores que 'beta'),
        // a ordem da layer Text é preservada.
        let updated = apply_analysis(
            "Projeto",
            1,
            "fn zeta() — atualizada\nfn alpha() — atualizada\nfn nova() — adicionada",
        )
        .unwrap();
        assert_eq!(
            updated["funcs"].as_str().unwrap(),
            "fn zeta() — atualizada\n✗ fn beta() — segunda na layer\nfn alpha() — atualizada\nfn nova() — adicionada"
        );

        // Consulta nominal (ORDER BY name) retorna em ordem alfabética, mas com `position` da layer Text.
        let listed = functions("Projeto", "src/lib.rs").unwrap();
        let names: Vec<&str> = listed["functions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["alpha", "beta", "nova", "zeta"]);
        let positions: Vec<i64> = listed["functions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["position"].as_i64().unwrap())
            .collect();
        assert_eq!(positions, vec![3, 2, 4, 1]);
    }

    #[test]
    fn impact_for_file_skips_unknown_tree_files_without_modifying_them() {
        let _dir = crate::storage::paths::TestDataDir::new("tree-impact-ro");
        let root = crate::storage::paths::data_dir().join("workspace");
        std::fs::create_dir_all(root.join("src")).unwrap();
        let target = root.join("src/lib.rs");
        std::fs::write(&target, "pub fn alpha() {}\n").unwrap();
        let canon_root = root.canonicalize().unwrap();
        let canon_target = target.canonicalize().unwrap();

        create("Valida").unwrap();
        save(
            "Valida",
            &Graph {
                nodes: vec![NodeIn {
                    id: 1,
                    name: "lib.rs".into(),
                    path: Some("src/lib.rs".into()),
                    node_type: "file".into(),
                    shape: "Archives".into(),
                    ..Default::default()
                }],
                arrows: vec![],
                meta: json!({}),
            },
        )
        .unwrap();

        let bad_path = file("Legada").unwrap();
        let bad_conn = Connection::open(&bad_path).unwrap();
        bad_conn
            .execute_batch("CREATE TABLE legacy(v TEXT); INSERT INTO legacy VALUES ('ok');")
            .unwrap();
        drop(bad_conn);
        let before = std::fs::read(&bad_path).unwrap();

        let matches = impact_for_file(&canon_root, &canon_target);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0]["tree"], "Valida");
        assert_eq!(std::fs::read(&bad_path).unwrap(), before);
    }
}
