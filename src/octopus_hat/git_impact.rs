//! Conecta o histórico Git aos nós e funções já cadastrados nas árvores SQLite.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MAX_MATCHES: usize = 80;

fn canonical_file(root: &Path, stored: &str) -> Option<PathBuf> {
    let p = Path::new(stored);
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    };
    joined.canonicalize().ok().filter(|p| p.starts_with(root))
}

/// Produz um mapa de impacto derivado: commits -> arquivos -> nós -> funções e relações.
/// Não altera árvores, histórico Git ou arquivos do projeto.
pub fn impact_map(workspace: &str, query: &str, limit: usize) -> Result<Value, String> {
    let root = PathBuf::from(workspace)
        .canonicalize()
        .map_err(|e| format!("Pasta autorizada indisponível: {e}"))?;
    let changes = crate::system::git_history::search_changed_files(
        &root.to_string_lossy(),
        query,
        limit.clamp(1, 30) * 10,
    )
    .map_err(|e| format!("Não foi possível consultar git.sqlite3: {e}"))?;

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
        let linked = crate::system::tree::impact_for_file(&root, &changed_abs);
        if linked.is_empty() {
            unmatched.push(json!({"commit":short_hash,"path":changed_path,"reason":"arquivo ainda não está vinculado a um nó de árvore"}));
        } else {
            results.push(json!({"commit":hash,"short_hash":short_hash,"authored_at":authored_at,"subject":subject,"changed_path":changed_path,"tree_matches":linked}));
        }
        if results.len() + unmatched.len() >= MAX_MATCHES {
            break;
        }
    }
    Ok(
        json!({"success":true,"operation":"git_tree_impact","commits_with_tree_matches":results.len(),"matches":results,"unmatched":unmatched,"note":"Mapa derivado somente para leitura. Relações são as já cadastradas nas árvores; nenhuma dependência é inferida automaticamente."}),
    )
}

pub async fn impact_map_async(
    workspace: String,
    query: String,
    limit: usize,
) -> Result<Value, String> {
    tokio::task::spawn_blocking(move || impact_map(&workspace, &query, limit))
        .await
        .map_err(|e| format!("Falha ao calcular impacto Git/Árvore: {e}"))?
}
