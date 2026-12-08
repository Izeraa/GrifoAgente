//! Conecta o histórico Git aos nós e funções já cadastrados nas árvores SQLite.
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MAX_MATCHES: usize = 80;

fn canonical_file(root: &Path, stored: &str) -> Option<PathBuf> {
    let p = Path::new(stored);
    let joined = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
    joined.canonicalize().ok().filter(|p| p.starts_with(root))
}

/// Produz um mapa de impacto derivado: commits -> arquivos -> nós -> funções e relações.
/// Não altera árvores, histórico Git ou arquivos do projeto.
pub fn impact_map(workspace: &str, query: &str, limit: usize) -> Result<Value, String> {
    let root = PathBuf::from(workspace).canonicalize().map_err(|e| format!("Pasta autorizada indisponível: {e}"))?;
    let changes = crate::git_history::search_changed_files(
        &root.to_string_lossy(),
        query,
        limit.clamp(1, 30) * 10,
    ).map_err(|e| format!("Não foi possível consultar git.sqlite3: {e}"))?;

    let mut trees = Vec::new();
    let tree_dir = crate::storage::paths::trees_dir();
    if let Ok(entries) = std::fs::read_dir(&tree_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|x| x.to_str()) == Some("sqlite") {
                if let Some(name) = path.file_stem().and_then(|x| x.to_str()) {
                    trees.push((name.to_string(), path));
                }
            }
        }
    }
    let mut results = Vec::new();
    let mut unmatched = Vec::new();
    for change in changes {
        let hash = change.hash;
        let short_hash = change.short_hash;
        let authored_at = change.authored_at;
        let subject = change.subject;
        let changed_path = change.path;
        let Some(changed_abs) = canonical_file(&root, &changed_path) else {
            unmatched.push(json!({"commit":short_hash,"path":changed_path,"reason":"arquivo ausente ou fora da pasta autorizada"}));
            continue;
        };
        let mut linked = Vec::new();
        for (tree_name, tree_path) in &trees {
            let tree = match Connection::open(tree_path) { Ok(c) => c, Err(_) => continue };
            let mut nodes = match tree.prepare("SELECT id,name,path,node_type FROM tree_nodes WHERE path IS NOT NULL AND path<>''") { Ok(s) => s, Err(_) => continue };
            let node_rows = match nodes.query_map([], |r| Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?))) {
                Ok(rows) => rows,
                Err(_) => continue,
            };
            for node in node_rows.flatten() {
                if canonical_file(&root, &node.2).as_ref() != Some(&changed_abs) { continue; }
                let mut fns = Vec::new();
                if let Ok(mut fs) = tree.prepare("SELECT name,signature,summary,status FROM tree_functions WHERE node_id=?1 ORDER BY name") {
                    if let Ok(rows) = fs.query_map([node.0], |r| Ok(json!({"name":r.get::<_,String>(0)?,"signature":r.get::<_,Option<String>>(1)?,"summary":r.get::<_,Option<String>>(2)?,"status":r.get::<_,String>(3)?}))) {
                        fns = rows.flatten().collect();
                    }
                }
                let mut incoming = Vec::new();
                let mut outgoing = Vec::new();
                if let Ok(mut rel) = tree.prepare("SELECT from_node_id,to_node_id,arrow_type,label FROM tree_arrows WHERE from_node_id=?1 OR to_node_id=?1") {
                    if let Ok(rows) = rel.query_map([node.0], |r| Ok(json!({"from":r.get::<_,i64>(0)?,"to":r.get::<_,i64>(1)?,"type":r.get::<_,String>(2)?,"label":r.get::<_,Option<String>>(3)?}))) {
                        for relation in rows.flatten() {
                            if relation["from"].as_i64()==Some(node.0) { outgoing.push(relation); } else { incoming.push(relation); }
                        }
                    }
                }
                linked.push(json!({"tree":tree_name,"node_id":node.0,"name":node.1,"path":node.2,"node_type":node.3,"functions":fns,"incoming":incoming,"outgoing":outgoing}));
            }
        }
        if linked.is_empty() {
            unmatched.push(json!({"commit":short_hash,"path":changed_path,"reason":"arquivo ainda não está vinculado a um nó de árvore"}));
        } else {
            results.push(json!({"commit":hash,"short_hash":short_hash,"authored_at":authored_at,"subject":subject,"changed_path":changed_path,"tree_matches":linked}));
        }
        if results.len() + unmatched.len() >= MAX_MATCHES { break; }
    }
    Ok(json!({"success":true,"operation":"git_tree_impact","commits_with_tree_matches":results.len(),"matches":results,"unmatched":unmatched,"note":"Mapa derivado somente para leitura. Relações são as já cadastradas nas árvores; nenhuma dependência é inferida automaticamente."}))
}

pub async fn impact_map_async(workspace: String, query: String, limit: usize) -> Result<Value,String> {
    tokio::task::spawn_blocking(move || impact_map(&workspace,&query,limit))
        .await.map_err(|e| format!("Falha ao calcular impacto Git/Árvore: {e}"))?
}
