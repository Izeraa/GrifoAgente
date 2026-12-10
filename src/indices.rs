//! Catálogo independente de índices lógicos § do projeto.
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

const RELATIONS: &[&str] = &["contains", "includes", "calls", "depends_on", "coexists"];
type R<T> = Result<T, String>;

const SCHEMA_VERSION: i64 = 1;
const SCHEMA_SQL: &str = "
CREATE TABLE logical_indices(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_key TEXT NOT NULL,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    classification TEXT NOT NULL DEFAULT 'system',
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    updated_at TEXT NOT NULL DEFAULT(datetime('now')),
    UNIQUE(project_key,code)
);
CREATE TABLE logical_index_nodes(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    tree_name TEXT NOT NULL,
    tree_node_id INTEGER NOT NULL,
    path TEXT,
    UNIQUE(tree_name,tree_node_id)
);
CREATE TABLE logical_index_files(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'member',
    source_tree TEXT,
    source_node_id INTEGER,
    UNIQUE(index_id,path)
);
CREATE TABLE logical_index_relations(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_key TEXT NOT NULL,
    from_index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    to_index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    relation TEXT NOT NULL CHECK(relation IN('contains','includes','calls','depends_on','coexists')),
    label TEXT,
    UNIQUE(from_index_id,to_index_id,relation),
    CHECK(from_index_id<>to_index_id)
);
CREATE INDEX idx_logical_project_code ON logical_indices(project_key,code);
CREATE INDEX idx_logical_nodes_index ON logical_index_nodes(index_id);
CREATE INDEX idx_logical_nodes_path ON logical_index_nodes(path);
CREATE INDEX idx_logical_files_path ON logical_index_files(path);
CREATE INDEX idx_logical_rel_from ON logical_index_relations(from_index_id);
CREATE INDEX idx_logical_rel_to ON logical_index_relations(to_index_id);
";

fn open_connection() -> R<Connection> {
    let c = Connection::open(crate::storage::paths::data_file(
        crate::storage::paths::DB_LOGICAL_INDICES,
    ))
    .map_err(|e| e.to_string())?;
    c.busy_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    c.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(|e| e.to_string())?;
    Ok(c)
}

fn validate_schema(conn: &Connection) -> R<()> {
    for table in [
        "logical_indices",
        "logical_index_nodes",
        "logical_index_files",
        "logical_index_relations",
    ] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists != 1 {
            return Err(format!(
                "Schema logical_indices.sqlite3 inválido: tabela {table} ausente."
            ));
        }
    }
    Ok(())
}

pub fn initialize() -> R<()> {
    let c = open_connection()?;
    let version: i64 = c
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version == SCHEMA_VERSION {
        return validate_schema(&c);
    }
    if version != 0 {
        return Err(format!("logical_indices.sqlite3 possui user_version={version}; esperado {SCHEMA_VERSION}. Nenhuma alteração foi feita."));
    }
    let objects: i64 = c.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view','trigger','index') AND name NOT LIKE 'sqlite_%'",
        [], |row| row.get(0)
    ).map_err(|e| e.to_string())?;
    if objects != 0 {
        return Err("logical_indices.sqlite3 já contém objetos sem versão reconhecida. O banco foi preservado sem alterações.".into());
    }
    c.execute_batch(&format!(
        "BEGIN IMMEDIATE;{SCHEMA_SQL}PRAGMA user_version={SCHEMA_VERSION};COMMIT;"
    ))
    .map_err(|e| e.to_string())?;
    validate_schema(&c)
}

fn connect() -> R<Connection> {
    initialize()?;
    open_connection()
}
fn normalize_code(raw: &str) -> R<String> {
    let raw = raw.trim();
    let code = raw.strip_prefix('§').unwrap_or(raw).trim();
    let parts: Vec<&str> = code.split('.').collect();
    if code.len() > 1024
        || parts.is_empty()
        || parts
            .iter()
            .any(|p| p.is_empty() || p.len() > 9 || !p.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(
            "Índice inválido: use componentes numéricos separados por ponto; cada componente pode ter até 9 dígitos e o código até 1024 caracteres (ex.: 1.2.0).".into(),
        );
    }
    Ok(parts.join("."))
}
fn required(v: &str, field: &str, max: usize) -> R<String> {
    let v = v.trim();
    if v.is_empty() || v.len() > max || v.contains('\0') {
        return Err(format!("Campo {field} inválido (máximo {max} caracteres)."));
    }
    Ok(v.to_string())
}
#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub struct IndexListQuery {
    pub project: Option<String>,
    pub q: Option<String>,
}
#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub struct IndexMapSyncInput {
    pub project: String,
    pub entries: Vec<IndexMapEntry>,
}
#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub struct IndexMapEntry {
    pub code: String,
    pub name: String,
    pub classification: String,
    pub description: String,
    pub tree_node_id: i64,
    pub path: Option<String>,
}
#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub struct IndexFileInput {
    pub path: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
pub struct IndexRelationInput {
    pub project: String,
    pub from_code: String,
    pub to_code: String,
    pub relation: String,
    pub label: Option<String>,
}

fn rows(project: &str, q: &str) -> R<Vec<Value>> {
    let c = connect()?;
    let mut st=c.prepare(
        "SELECT i.id,i.project_key,i.code,i.name,i.classification,i.description,
         COALESCE((SELECT GROUP_CONCAT(f.path,char(10)) FROM logical_index_files f WHERE f.index_id=i.id),''),
         (SELECT COUNT(*) FROM logical_index_nodes n WHERE n.index_id=i.id)
         FROM logical_indices i
         WHERE (?1='' OR i.project_key=?1)
           AND (?2='' OR i.code LIKE ?3 OR i.name LIKE ?3 OR i.description LIKE ?3 OR
                EXISTS(SELECT 1 FROM logical_index_files f WHERE f.index_id=i.id AND f.path LIKE ?3))
         ORDER BY i.code LIMIT 500").map_err(|e|e.to_string())?;
    let pat = format!("%{q}%");
    let it=st.query_map(params![project,q,pat],|r|{
        let paths:String=r.get(6)?;
        Ok(json!({"id":r.get::<_,i64>(0)?,"project":r.get::<_,String>(1)?,"code":r.get::<_,String>(2)?,
            "name":r.get::<_,String>(3)?,"classification":r.get::<_,String>(4)?,"description":r.get::<_,String>(5)?,
            "file_paths":paths.split('\n').filter(|x|!x.is_empty()).collect::<Vec<_>>(),"mapped_nodes":r.get::<_,i64>(7)?}))
    }).map_err(|e|e.to_string())?;
    it.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}
#[derive(Debug, Deserialize, Default)]
#[serde(default)]
pub struct IndexUpsertInput {
    pub project: String,
    pub code: String,
    pub name: String,
    pub classification: String,
    pub description: String,
}

pub fn upsert(x: IndexUpsertInput) -> R<Value> {
    let project = required(&x.project, "project", 2048)?;
    let code = normalize_code(&x.code)?;
    let name = required(&x.name, "name", 200)?;
    let class = if x.classification.trim().is_empty() {
        "system"
    } else {
        x.classification.trim()
    };
    if class.len() > 64 || x.description.len() > 4000 || x.description.contains('\0') {
        return Err("Metadados do índice inválidos.".into());
    }
    let c = connect()?;
    c.execute("INSERT INTO logical_indices(project_key,code,name,classification,description) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(project_key,code) DO UPDATE SET name=excluded.name,classification=excluded.classification,description=excluded.description,updated_at=datetime('now')",params![project,code,name,class,x.description.trim()]).map_err(|e|e.to_string())?;
    let id: i64 = c
        .query_row(
            "SELECT id FROM logical_indices WHERE project_key=?1 AND code=?2",
            params![project, code],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    get(id)
}

pub fn list(project: Option<&str>, q: Option<&str>) -> R<Value> {
    let project = project.unwrap_or("").trim();
    Ok(json!({"project":project,"indices":rows(project,q.unwrap_or("").trim())?}))
}
pub fn get(id: i64) -> R<Value> {
    let c = connect()?;
    let mut v:Value=c.query_row("SELECT id,project_key,code,name,classification,description,created_at,updated_at FROM logical_indices WHERE id=?1",[id],|r|
        Ok(json!({"id":r.get::<_,i64>(0)?,"project":r.get::<_,String>(1)?,"code":r.get::<_,String>(2)?,
        "name":r.get::<_,String>(3)?,"classification":r.get::<_,String>(4)?,"description":r.get::<_,String>(5)?,
        "created_at":r.get::<_,String>(6)?,"updated_at":r.get::<_,String>(7)?}))).optional().map_err(|e|e.to_string())?
        .ok_or_else(||"Índice não encontrado.".to_string())?;
    let mut st=c.prepare("SELECT tree_name,tree_node_id,path FROM logical_index_nodes WHERE index_id=?1 ORDER BY tree_name,tree_node_id").map_err(|e|e.to_string())?;
    let it=st.query_map([id],|r|Ok(json!({"tree":r.get::<_,String>(0)?,"node_id":r.get::<_,i64>(1)?,"path":r.get::<_,Option<String>>(2)?}))).map_err(|e|e.to_string())?;
    v["mapped_nodes"] = json!(it
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?);
    let mut st=c.prepare("SELECT id,path,role,source_tree,source_node_id FROM logical_index_files WHERE index_id=?1 ORDER BY path").map_err(|e|e.to_string())?;
    let it=st.query_map([id],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"path":r.get::<_,String>(1)?,"role":r.get::<_,String>(2)?,"source_tree":r.get::<_,Option<String>>(3)?,"source_node_id":r.get::<_,Option<i64>>(4)?}))).map_err(|e|e.to_string())?;
    v["files"] = json!(it
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?);
    let mut st=c.prepare("SELECT r.id,r.relation,r.label,CASE WHEN r.from_index_id=?1 THEN 'outgoing' ELSE 'incoming' END,a.code,a.name,b.code,b.name FROM logical_index_relations r JOIN logical_indices a ON a.id=r.from_index_id JOIN logical_indices b ON b.id=r.to_index_id WHERE r.from_index_id=?1 OR r.to_index_id=?1 ORDER BY r.id").map_err(|e|e.to_string())?;
    let it=st.query_map([id],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"relation":r.get::<_,String>(1)?,"label":r.get::<_,Option<String>>(2)?,"direction":r.get::<_,String>(3)?,"from":{"code":r.get::<_,String>(4)?,"name":r.get::<_,String>(5)?},"to":{"code":r.get::<_,String>(6)?,"name":r.get::<_,String>(7)?}}))).map_err(|e|e.to_string())?;
    v["relations"] = json!(it
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?);
    Ok(v)
}
/// Sincroniza somente as associações do mapa; o catálogo lógico sobrevive à Árvore.
pub fn sync_map(tree: &str, input: IndexMapSyncInput) -> R<Value> {
    let tree = required(tree, "tree_name", 128)?;
    let project = required(&input.project, "project", 2048)?;
    if input.entries.len() > 2000 {
        return Err("Um mapa aceita no máximo 2.000 associações.".into());
    }
    let mut c = connect()?;
    let tx = c.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "DELETE FROM logical_index_nodes WHERE tree_name=?1",
        [&tree],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "DELETE FROM logical_index_files WHERE source_tree=?1",
        [&tree],
    )
    .map_err(|e| e.to_string())?;
    let mut mapped = 0usize;
    for e in &input.entries {
        let code = normalize_code(&e.code)?;
        let name = required(&e.name, "name", 200)?;
        let class = if e.classification.trim().is_empty() {
            "system"
        } else {
            e.classification.trim()
        };
        if class.len() > 64
            || e.description.len() > 4000
            || e.description.contains('\0')
            || e.tree_node_id <= 0
        {
            return Err("Metadados do índice ou ID do nó inválidos.".into());
        }
        if let Some(p) = e.path.as_deref() {
            if p.len() > 2048 || p.contains('\0') || p.contains('\n') || p.contains('\r') {
                return Err("Caminho inválido.".into());
            }
        }
        tx.execute("INSERT INTO logical_indices(project_key,code,name,classification,description) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(project_key,code) DO UPDATE SET name=CASE WHEN excluded.classification='system' THEN excluded.name ELSE logical_indices.name END,classification=CASE WHEN excluded.classification='system' THEN excluded.classification ELSE logical_indices.classification END,description=CASE WHEN excluded.classification='system' AND excluded.description<>'' THEN excluded.description ELSE logical_indices.description END,updated_at=datetime('now')",params![project,code,name,class,e.description.trim()]).map_err(|e|e.to_string())?;
        let id: i64 = tx
            .query_row(
                "SELECT id FROM logical_indices WHERE project_key=?1 AND code=?2",
                params![project, code],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        tx.execute("INSERT INTO logical_index_nodes(index_id,tree_name,tree_node_id,path) VALUES(?1,?2,?3,?4) ON CONFLICT(tree_name,tree_node_id) DO UPDATE SET index_id=excluded.index_id,path=excluded.path",params![id,tree,e.tree_node_id,e.path]).map_err(|e|e.to_string())?;
        if let Some(path) = e.path.as_deref().filter(|p| !p.trim().is_empty()) {
            tx.execute("INSERT INTO logical_index_files(index_id,path,role,source_tree,source_node_id) VALUES(?1,?2,'member',?3,?4) ON CONFLICT(index_id,path) DO UPDATE SET source_tree=excluded.source_tree,source_node_id=excluded.source_node_id",params![id,path,tree,e.tree_node_id]).map_err(|e|e.to_string())?;
        }
        mapped += 1;
    }
    let total: i64 = tx
        .query_row(
            "SELECT COUNT(DISTINCT index_id) FROM logical_index_nodes WHERE tree_name=?1",
            [&tree],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(json!({"tree":tree,"project":project,"mapped_nodes":mapped,"distinct_indices":total}))
}

/// Consulta paginada para consumidores de conhecimento. Esta API nunca inicializa,
/// migra ou cria o banco: abre um arquivo existente estritamente em modo somente leitura.
pub fn knowledge_snapshot(offset: usize, limit: usize) -> R<Value> {
    use rusqlite::OpenFlags;

    let path = crate::storage::paths::data_file(crate::storage::paths::DB_LOGICAL_INDICES);
    if !path.is_file() {
        return Err(
            "Banco logical_indices.sqlite3 ausente; a consulta não criou um arquivo.".into(),
        );
    }
    let conn =
        Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| {
            format!("Não foi possível abrir logical_indices.sqlite3 somente para leitura: {e}")
        })?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version != SCHEMA_VERSION {
        return Err(format!(
            "Versão do banco lógico não reconhecida: {version}; esperado {SCHEMA_VERSION}."
        ));
    }
    validate_schema(&conn)?;

    let limit = limit.clamp(1, 512);
    let mut statement = conn
        .prepare("SELECT id FROM logical_indices ORDER BY project_key, code LIMIT ?1 OFFSET ?2")
        .map_err(|e| e.to_string())?;
    let ids = statement
        .query_map(params![limit as i64 + 1, offset as i64], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    drop(statement);

    let has_more = ids.len() > limit;
    let mut indices = Vec::with_capacity(ids.len().min(limit));
    for id in ids.into_iter().take(limit) {
        let mut value: Value = conn
            .query_row(
                "SELECT id,project_key,code,name,classification,description,created_at,updated_at
             FROM logical_indices WHERE id=?1",
                [id],
                |row| {
                    Ok(json!({
                        "id": row.get::<_, i64>(0)?,
                        "project": row.get::<_, String>(1)?,
                        "code": row.get::<_, String>(2)?,
                        "name": row.get::<_, String>(3)?,
                        "classification": row.get::<_, String>(4)?,
                        "description": row.get::<_, String>(5)?,
                        "created_at": row.get::<_, String>(6)?,
                        "updated_at": row.get::<_, String>(7)?
                    }))
                },
            )
            .map_err(|e| e.to_string())?;

        let mut nodes_stmt = conn
            .prepare(
                "SELECT tree_name,tree_node_id,path FROM logical_index_nodes
             WHERE index_id=?1 ORDER BY tree_name,tree_node_id",
            )
            .map_err(|e| e.to_string())?;
        let nodes = nodes_stmt
            .query_map([id], |row| {
                Ok(json!({
                    "tree": row.get::<_, String>(0)?,
                    "node_id": row.get::<_, i64>(1)?,
                    "path": row.get::<_, Option<String>>(2)?
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?;
        drop(nodes_stmt);

        let mut files_stmt = conn
            .prepare(
                "SELECT id,path,role,source_tree,source_node_id FROM logical_index_files
             WHERE index_id=?1 ORDER BY path",
            )
            .map_err(|e| e.to_string())?;
        let files = files_stmt
            .query_map([id], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "path": row.get::<_, String>(1)?,
                    "role": row.get::<_, String>(2)?,
                    "source_tree": row.get::<_, Option<String>>(3)?,
                    "source_node_id": row.get::<_, Option<i64>>(4)?
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?;
        drop(files_stmt);

        let mut relations_stmt = conn
            .prepare(
                "SELECT r.id,r.relation,r.label,
                    CASE WHEN r.from_index_id=?1 THEN 'outgoing' ELSE 'incoming' END,
                    a.code,a.name,b.code,b.name,a.project_key,b.project_key
             FROM logical_index_relations r
             JOIN logical_indices a ON a.id=r.from_index_id
             JOIN logical_indices b ON b.id=r.to_index_id
             WHERE r.from_index_id=?1 OR r.to_index_id=?1 ORDER BY r.id",
            )
            .map_err(|e| e.to_string())?;
        let relations = relations_stmt
            .query_map([id], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "relation": row.get::<_, String>(1)?,
                    "label": row.get::<_, Option<String>>(2)?,
                    "direction": row.get::<_, String>(3)?,
                    "from": {
                        "project": row.get::<_, String>(8)?,
                        "code": row.get::<_, String>(4)?,
                        "name": row.get::<_, String>(5)?
                    },
                    "to": {
                        "project": row.get::<_, String>(9)?,
                        "code": row.get::<_, String>(6)?,
                        "name": row.get::<_, String>(7)?
                    }
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?;
        drop(relations_stmt);

        value["mapped_nodes"] = json!(nodes);
        value["files"] = json!(files);
        value["relations"] = json!(relations);
        indices.push(value);
    }

    Ok(json!({
        "offset": offset,
        "limit": limit,
        "has_more": has_more,
        "indices": indices
    }))
}

pub fn search(project: &str, terms: &[String], limit: usize) -> R<Value> {
    let mut scored: Vec<(usize, Value)> = rows(project.trim(), "")?
        .into_iter()
        .filter_map(|v| {
            let h = format!(
                "{} {} {} {}",
                v["code"].as_str().unwrap_or(""),
                v["name"].as_str().unwrap_or(""),
                v["description"].as_str().unwrap_or(""),
                v["file_paths"]
            )
            .to_lowercase();
            let score = terms
                .iter()
                .filter(|t| h.contains(&t.to_lowercase()))
                .count();
            if terms.is_empty() || score > 0 {
                Some((score, v))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| {
            a.1["code"]
                .as_str()
                .unwrap_or("")
                .cmp(b.1["code"].as_str().unwrap_or(""))
        })
    });
    Ok(
        json!({"project":project,"matches":scored.into_iter().take(limit.clamp(1,100)).map(|(n,mut v)|{v["keyword_matches"]=json!(n);v}).collect::<Vec<_>>()}),
    )
}
pub fn manifest(project: &str) -> R<String> {
    let mut out = String::from(
        "# Catálogo de índices lógicos §\n# Código e caminho são informações separadas.\n",
    );
    for v in rows(project.trim(), "")? {
        out.push_str(&format!(
            "§ {} — {} [{}]",
            v["code"].as_str().unwrap_or("?"),
            v["name"].as_str().unwrap_or("?"),
            v["classification"].as_str().unwrap_or("system")
        ));
        if let Some(d) = v["description"].as_str().filter(|s| !s.is_empty()) {
            out.push_str(&format!(" — {d}"));
        }
        if let Some(ps) = v["file_paths"].as_array() {
            for p in ps.iter().filter_map(Value::as_str) {
                out.push_str(&format!("\n    arquivo/local: {p}"));
            }
        }
        out.push('\n');
    }
    Ok(out)
}
pub fn add_file(index_id: i64, input: IndexFileInput) -> R<Value> {
    let path = required(&input.path, "path", 2048)?;
    if path.contains('\n') || path.contains('\r') {
        return Err("Caminho inválido.".into());
    }
    let role = if input.role.trim().is_empty() {
        "member"
    } else {
        input.role.trim()
    };
    if role.len() > 64 {
        return Err("A função do arquivo aceita no máximo 64 caracteres.".into());
    }
    let c = connect()?;
    c.execute("INSERT INTO logical_index_files(index_id,path,role) VALUES(?1,?2,?3) ON CONFLICT(index_id,path) DO UPDATE SET role=excluded.role",params![index_id,path,role]).map_err(|e|e.to_string())?;
    let id: i64 = c
        .query_row(
            "SELECT id FROM logical_index_files WHERE index_id=?1 AND path=?2",
            params![index_id, path],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(json!({"id":id,"index_id":index_id,"path":path,"role":role}))
}
pub fn delete_file(file_id: i64) -> R<Value> {
    let n = connect()?
        .execute("DELETE FROM logical_index_files WHERE id=?1", [file_id])
        .map_err(|e| e.to_string())?;
    Ok(json!({"deleted":n>0,"id":file_id}))
}

pub fn add_relation(x: IndexRelationInput) -> R<Value> {
    let project = required(&x.project, "project", 2048)?;
    let from = normalize_code(&x.from_code)?;
    let to = normalize_code(&x.to_code)?;
    if from == to {
        return Err("Um índice não pode se relacionar consigo mesmo.".into());
    }
    if !RELATIONS.contains(&x.relation.as_str()) {
        return Err("Tipo de relação inválido.".into());
    }
    if x.label.as_deref().map_or(false, |s| s.len() > 300) {
        return Err("Rótulo muito longo.".into());
    }
    let c = connect()?;
    let mut a: i64 = c
        .query_row(
            "SELECT id FROM logical_indices WHERE project_key=?1 AND code=?2",
            params![project, from],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Índice § {from} não encontrado."))?;
    let mut b: i64 = c
        .query_row(
            "SELECT id FROM logical_indices WHERE project_key=?1 AND code=?2",
            params![project, to],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Índice § {to} não encontrado."))?;
    if x.relation == "coexists" && a > b {
        std::mem::swap(&mut a, &mut b);
    }
    c.execute("INSERT OR IGNORE INTO logical_index_relations(project_key,from_index_id,to_index_id,relation,label) VALUES(?1,?2,?3,?4,?5)",params![project,a,b,x.relation,x.label]).map_err(|e|e.to_string())?;
    let id:i64=c.query_row("SELECT id FROM logical_index_relations WHERE from_index_id=?1 AND to_index_id=?2 AND relation=?3",params![a,b,x.relation],|r|r.get(0)).map_err(|e|e.to_string())?;
    Ok(json!({"id":id,"project":project,"from":from,"to":to,"relation":x.relation}))
}
pub fn delete_relation(id: i64) -> R<Value> {
    let n = connect()?
        .execute("DELETE FROM logical_index_relations WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(json!({"deleted":n>0,"id":id}))
}
pub fn delete(id: i64) -> R<Value> {
    let n = connect()?
        .execute("DELETE FROM logical_indices WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("Índice não encontrado.".into());
    }
    Ok(json!({"deleted":true,"id":id}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_arbitrarily_deep_hierarchical_codes() {
        assert_eq!(normalize_code("§ 1.2.0").unwrap(), "1.2.0");
        assert_eq!(normalize_code("1").unwrap(), "1");
        assert_eq!(normalize_code("1.2.3.4.5").unwrap(), "1.2.3.4.5");
        let deep = (0..24).map(|n| n.to_string()).collect::<Vec<_>>().join(".");
        assert_eq!(normalize_code(&deep).unwrap(), deep);
    }
    #[test]
    fn rejects_invalid_components_and_oversized_codes() {
        for code in ["", "1..2", "1.a", ".1", "1."] {
            assert!(normalize_code(code).is_err(), "{code}");
        }
        let oversized = format!("{}.1", vec!["1"; 513].join("."));
        assert!(normalize_code(&oversized).is_err());
        assert!(normalize_code("1.1234567890").is_err());
    }
}

#[cfg(test)]
mod database_tests {
    use super::*;

    #[test]
    fn creates_versioned_logical_indices_database() {
        let _dir = crate::storage::paths::TestDataDir::new("logical-indices-schema");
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
        let fk_errors: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(fk_errors, 0);
        let result = upsert(IndexUpsertInput {
            project: "demo".into(),
            code: "1.2".into(),
            name: "Core".into(),
            classification: "system".into(),
            description: "Área principal".into(),
        })
        .unwrap();
        assert_eq!(result["code"], "1.2");
    }

    #[test]
    fn refuses_unknown_nonempty_database_without_modifying_it() {
        let _dir = crate::storage::paths::TestDataDir::new("logical-indices-unknown");
        let path = crate::storage::paths::data_file(crate::storage::paths::DB_LOGICAL_INDICES);
        let conn = Connection::open(path).unwrap();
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
