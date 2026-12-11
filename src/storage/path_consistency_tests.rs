//! Prova que os módulos que usam SQLite leem e gravam no MESMO diretório de dados.
//!
//! Regressão de A1: `git_impact` (antigo `knowledge`) usava caminhos relativos antigos; o índice técnico de símbolos
//! agora possui arquivo próprio. Este teste garante que cada módulo grava no diretório de dados
//! centralizado e que o histórico de conversas não volta a ser criado dentro de grifo.sqlite3.
//!
//! Este teste também verifica duas garantias de integridade:
//! - o inventário de bancos (`paths::inventory_for`) contém EXATAMENTE os arquivos SQLite que
//!   existem no diretório de dados depois de inicializar tudo (nenhum banco fora do inventário);
//! - nenhum local antigo (relativo ao diretório atual) é criado ou modificado, comparando o
//!   CONTEÚDO (hash SHA-256), e não só tamanho ou data.
//!
//! Nomes de arquivos SQLite não são escritos como literais aqui de propósito: o teste
//! `every_sqlite_name_in_the_sources_is_inventoried` (storage::paths) exige que todo literal fora
//! de `paths.rs` esteja no inventário, então este arquivo usa as constantes de `storage::paths`.
use crate::database;
use crate::intelligence::providers::store as provider_store;
use crate::octopus_hat::git_impact;
use crate::storage::paths::{self, TestDataDir};
use crate::system::git_history::{self, GitCommitRecord};
use crate::system::{symbols, tree, workspace};
use crate::{ant_hat, indices, sentinel};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

const TREE_NAME: &str = "arvore-consistencia";

/// Impressão digital do conteúdo: hash dos bytes (arquivo), nomes ordenados (pasta) ou `None`.
fn fingerprint(path: &str) -> Option<String> {
    let path = Path::new(path);
    if path.is_dir() {
        let mut names: Vec<String> = std::fs::read_dir(path)
            .ok()?
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        return Some(format!("dir:{}", names.join(",")));
    }
    let bytes = std::fs::read(path).ok()?;
    let digest = Sha256::digest(&bytes);
    Some(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Estado dos locais ANTIGOS (relativos ao diretório atual) que não podem ser tocados.
fn legacy_fingerprints() -> Vec<Option<String>> {
    let old_tree = format!("GrifoAgente/trees/{TREE_NAME}.{}", paths::TREE_EXTENSION);
    [
        paths::DB_MAIN,
        paths::DB_PROJECTS,
        paths::DB_TASKS,
        paths::DB_SYMBOLS,
        paths::DB_GIT,
        paths::DB_PROVIDERS,
        paths::TREES_SUBDIR,
        old_tree.as_str(),
    ]
    .iter()
    .map(|path| fingerprint(path))
    .collect()
}

/// Todo arquivo SQLite sob o diretório de dados (exceto `backups/` e `bkp/`), com rótulo `a/b.ext`.
fn sqlite_files_under(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if prefix.is_empty() && (name == "backups" || name == "bkp") {
                continue;
            }
            sqlite_files_under(&path, &format!("{prefix}{name}/"), out);
        } else if matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("sqlite") | Some("sqlite3")
        ) {
            out.push(format!("{prefix}{name}"));
        }
    }
}

#[test]
fn all_sqlite_modules_share_the_data_dir_and_leave_legacy_locations_alone() {
    let data = TestDataDir::new("consistency");
    let legacy_before = legacy_fingerprints();

    database::initialize().unwrap();
    git_history::initialize().unwrap();
    provider_store::initialize().unwrap();
    indices::initialize().unwrap();
    ant_hat::initialize().unwrap();
    sentinel::initialize().unwrap();
    crate::colmeia::initialize().unwrap();
    workspace::projects::initialize().unwrap();
    crate::storage::task_repository::initialize().unwrap();

    // Workspace de teste com duas funções que se chamam.
    let workspace = data.path().join("workspace");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::write(
        workspace.join("lib.rs"),
        "fn alpha() { beta(); }\nfn beta() {}\n",
    )
    .unwrap();
    let root = workspace.canonicalize().unwrap();
    let root_text = root.to_string_lossy().to_string();

    // `symbols` grava exclusivamente em symbols.sqlite3, separado do banco central.
    symbols::index(&root_text).unwrap();
    let symbols_db = Connection::open_with_flags(
        data.path().join(paths::DB_SYMBOLS),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let symbol_rows: i64 = symbols_db
        .query_row("SELECT count(*) FROM code_symbols", [], |row| row.get(0))
        .unwrap();
    assert!(
        symbol_rows >= 2,
        "símbolos não foram gravados no diretório de dados"
    );
    drop(symbols_db);

    // `database` grava o histórico Git; `tree` grava a árvore; `git_impact` precisa ler os dois.
    git_history::store_git_history(
        &root_text,
        "main",
        "h1",
        &[GitCommitRecord {
            hash: "h1".to_string(),
            short_hash: "h1".to_string(),
            author: "autor".to_string(),
            authored_at: "2026-01-01T00:00:00Z".to_string(),
            subject: "commit de teste".to_string(),
            files: vec!["lib.rs".to_string()],
        }],
    )
    .unwrap();
    tree::create(TREE_NAME).unwrap();
    tree::scan(TREE_NAME, &root).unwrap();

    let impact: Value = git_impact::impact_map(&root_text, "", 10).unwrap();
    assert_eq!(impact["commits_with_tree_matches"], 1, "{impact}");
    assert_eq!(
        impact["matches"][0]["tree_matches"][0]["tree"], TREE_NAME,
        "{impact}"
    );

    // O arquivo da árvore está dentro do diretório de dados.
    let tree_file = paths::trees_dir().join(format!("{TREE_NAME}.{}", paths::TREE_EXTENSION));
    assert!(tree_file.is_file());
    assert!(tree_file.starts_with(data.path()));

    // O inventário contém EXATAMENTE os bancos que existem em disco (nenhum fora dele).
    let mut on_disk = Vec::new();
    sqlite_files_under(data.path(), "", &mut on_disk);
    on_disk.sort();
    let mut inventoried: Vec<String> =
        paths::inventory_for(data.path(), Path::new("/nao/existe/legado"))
            .into_iter()
            .map(|database| database.label)
            .collect();
    inventoried.sort();
    assert_eq!(
        inventoried, on_disk,
        "há banco SQLite fora do inventário (ou inventário com arquivo inexistente)"
    );
    for expected in [
        paths::DB_MEMORY,
        paths::DB_PROJECTS,
        paths::DB_TASKS,
        paths::DB_SYMBOLS,
        paths::DB_GIT,
        paths::DB_PROVIDERS,
        paths::DB_LOGICAL_INDICES,
        paths::DB_WORK_TASKS,
        paths::DB_SENTINEL,
        paths::DB_COLMEIA,
    ] {
        assert!(
            on_disk.iter().any(|label| label == expected),
            "{expected} deveria existir após a inicialização: {on_disk:?}"
        );
    }

    // Nenhum módulo criou ou alterou algo nos locais antigos (conteúdo idêntico).
    assert_eq!(
        legacy_fingerprints(),
        legacy_before,
        "algum módulo gravou fora do diretório de dados"
    );
}
