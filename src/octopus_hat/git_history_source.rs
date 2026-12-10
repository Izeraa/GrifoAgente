//! Adaptador do histórico Git persistido para o OctopusHAT.
//!
//! git_history.rs continua proprietário do SQLite e de suas regras. Este módulo
//! apenas transforma snapshots read-only em conhecimento com proveniência explícita.

use super::{
    KnowledgeBundle, KnowledgeItem, KnowledgeReference, KnowledgeReliability, KnowledgeSource,
    MAX_BUNDLE_ITEMS, MAX_ITEM_CONTENT_BYTES,
};
use serde_json::Value;

const PAGE_SIZE: usize = 16;

/// Carrega o histórico Git já sincronizado de um workspace existente.
/// Não executa Git, não sincroniza, não inicializa nem modifica git.sqlite3.
pub fn load_git_history_knowledge(workspace: &str) -> Result<KnowledgeBundle, String> {
    let mut bundle = KnowledgeBundle::default();
    let mut offset = 0usize;

    loop {
        let snapshot =
            crate::system::git_history::knowledge_snapshot(workspace, offset, PAGE_SIZE)?;
        let commits = snapshot
            .get("commits")
            .and_then(Value::as_array)
            .ok_or_else(|| "A API do histórico Git retornou uma página inválida.".to_string())?;
        let has_more = snapshot
            .get("has_more")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let repo_id = snapshot
            .get("repo_id")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                "A API do histórico Git não informou a identidade do repositório.".to_string()
            })?;
        let workspace_path = snapshot
            .get("workspace")
            .and_then(Value::as_str)
            .unwrap_or(workspace);

        if commits.is_empty() {
            if has_more {
                bundle.record_omission(
                    "A paginação do histórico Git informou continuidade sem retornar commits.",
                )?;
            }
            break;
        }

        if bundle.items.len() >= MAX_BUNDLE_ITEMS {
            bundle.record_omission(format!(
                "Há mais páginas do histórico Git após o limite de {MAX_BUNDLE_ITEMS} itens; as demais não foram consultadas."
            ))?;
            break;
        }

        let content = serde_json::to_string_pretty(&snapshot)
            .map_err(|error| format!("Não foi possível serializar o histórico Git: {error}"))?;
        if content.len() > MAX_ITEM_CONTENT_BYTES {
            bundle.record_omission(format!(
                "Página do histórico Git do workspace '{workspace_path}' excede 64 KiB e foi omitida integralmente."
            ))?;
        } else {
            let item = KnowledgeItem {
                id: format!("git-history:{repo_id}:{offset}"),
                subject: format!("Histórico Git — workspace {repo_id}"),
                content,
                // O banco contém observações de sincronizações anteriores; elas não
                // comprovam o estado atual do repositório ou dos arquivos.
                reliability: KnowledgeReliability::HistoricalUnverified,
                reference: KnowledgeReference {
                    source: KnowledgeSource::GitHistory,
                    reference_id: format!("Database/git.sqlite3#{repo_id}:{offset}"),
                    path: Some(
                        crate::storage::paths::data_file(crate::storage::paths::DB_GIT)
                            .display()
                            .to_string(),
                    ),
                    revision: None,
                },
                tags: vec![
                    "git-history".into(),
                    "commits".into(),
                    "files".into(),
                    "workspace".into(),
                ],
            };

            if let Err(error) = bundle.push(item) {
                bundle.record_omission(format!(
                    "Página do histórico Git não coube no pacote: {error}"
                ))?;
                break;
            }
        }

        offset = offset.saturating_add(commits.len());
        if !has_more {
            break;
        }
    }

    bundle.validate()?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::git_history::GitCommitRecord;

    #[test]
    fn loads_persisted_history_as_historical_unverified_without_modifying_database() {
        let guard = crate::storage::paths::TestDataDir::new("octopus-git-history");
        let workspace = guard.path().join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        let workspace_text = workspace
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .into_owned();

        crate::system::git_history::store_git_history(
            &workspace_text,
            "main",
            "abc123",
            &[GitCommitRecord {
                hash: "abc123".into(),
                short_hash: "abc123".into(),
                author: "author".into(),
                authored_at: "2026-01-01T00:00:00Z".into(),
                subject: "adapter test".into(),
                files: vec!["src/lib.rs".into()],
            }],
        )
        .unwrap();

        let database = crate::storage::paths::data_file(crate::storage::paths::DB_GIT);
        let before = std::fs::read(&database).unwrap();
        let bundle = load_git_history_knowledge(&workspace_text).unwrap();
        let after = std::fs::read(&database).unwrap();

        assert_eq!(before, after);
        assert_eq!(bundle.items.len(), 1);
        assert_eq!(
            bundle.items[0].reliability,
            KnowledgeReliability::HistoricalUnverified
        );
        assert_eq!(
            bundle.items[0].reference.source,
            KnowledgeSource::GitHistory
        );
        assert!(bundle.items[0].content.contains("adapter test"));
        assert!(bundle.items[0].content.contains("src/lib.rs"));
        assert!(bundle.validate().is_ok());
    }

    #[test]
    fn does_not_create_missing_git_database() {
        let guard = crate::storage::paths::TestDataDir::new("octopus-git-history-missing");
        let workspace = guard.path().join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        let database = crate::storage::paths::data_file(crate::storage::paths::DB_GIT);

        assert!(!database.exists());
        assert!(load_git_history_knowledge(workspace.to_str().unwrap()).is_err());
        assert!(!database.exists());
    }
}
