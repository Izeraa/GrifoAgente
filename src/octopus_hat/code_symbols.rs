//! Adaptador do índice técnico de símbolos e chamadas para o OctopusHAT.
//!
//! symbols.rs permanece proprietário da indexação lexical e do schema. Este módulo
//! apenas consulta snapshots paginados em modo estritamente read-only.

use super::{
    KnowledgeBundle, KnowledgeItem, KnowledgeReference, KnowledgeReliability, KnowledgeSource,
    MAX_BUNDLE_ITEMS, MAX_ITEM_CONTENT_BYTES,
};
use serde_json::Value;

const PAGE_SIZE: usize = 16;

/// Carrega o índice técnico já existente de um workspace.
/// Não indexa arquivos, não atualiza hashes e não cria o banco symbols.sqlite3.
pub fn load_code_symbol_knowledge(workspace: &str) -> Result<KnowledgeBundle, String> {
    let mut bundle = KnowledgeBundle::default();
    let mut symbol_offset = 0usize;
    let mut call_offset = 0usize;

    loop {
        let snapshot = crate::system::symbols::knowledge_snapshot(
            workspace,
            symbol_offset,
            call_offset,
            PAGE_SIZE,
        )?;
        let symbols = snapshot
            .get("symbols")
            .and_then(Value::as_array)
            .ok_or_else(|| "A API de símbolos retornou uma página inválida.".to_string())?;
        let calls = snapshot
            .get("calls")
            .and_then(Value::as_array)
            .ok_or_else(|| "A API de chamadas retornou uma página inválida.".to_string())?;
        let has_more_symbols = snapshot
            .get("has_more_symbols")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let has_more_calls = snapshot
            .get("has_more_calls")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let repo_id = snapshot
            .get("repo_id")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                "A API de símbolos não informou a identidade do workspace.".to_string()
            })?;
        let workspace_path = snapshot
            .get("workspace")
            .and_then(Value::as_str)
            .unwrap_or(workspace);

        if symbols.is_empty() && calls.is_empty() {
            if has_more_symbols || has_more_calls {
                bundle.record_omission(
                    "A paginação do índice técnico informou continuidade sem retornar registros.",
                )?;
            }
            break;
        }

        if bundle.items.len() >= MAX_BUNDLE_ITEMS {
            bundle.record_omission(format!(
                "Há mais registros no índice técnico após o limite de {MAX_BUNDLE_ITEMS} itens; os demais não foram consultados."
            ))?;
            break;
        }

        let page = serde_json::to_string_pretty(&snapshot).map_err(|error| {
            format!("Não foi possível serializar a página do índice técnico: {error}")
        })?;
        if page.len() > MAX_ITEM_CONTENT_BYTES {
            bundle.record_omission(format!(
                "Página do índice técnico do workspace '{workspace_path}' excede 64 KiB e foi omitida integralmente."
            ))?;
        } else {
            let item = KnowledgeItem {
                id: format!("code-symbol-index:{repo_id}:s{symbol_offset}:c{call_offset}"),
                subject: format!("Índice técnico de código — workspace {repo_id}"),
                content: page,
                reliability: KnowledgeReliability::Observed,
                reference: KnowledgeReference {
                    source: KnowledgeSource::CodeSymbolIndex,
                    reference_id: format!(
                        "Database/symbols.sqlite3#{repo_id}:s{symbol_offset}:c{call_offset}"
                    ),
                    path: Some(
                        crate::storage::paths::data_file(crate::storage::paths::DB_SYMBOLS)
                            .display()
                            .to_string(),
                    ),
                    revision: None,
                },
                tags: vec![
                    "code-symbol-index".into(),
                    "rust".into(),
                    "symbols".into(),
                    "calls".into(),
                    "workspace".into(),
                ],
            };

            if let Err(error) = bundle.push(item) {
                bundle.record_omission(format!(
                    "Página do índice técnico não coube no pacote: {error}"
                ))?;
                break;
            }
        }

        symbol_offset = symbol_offset.saturating_add(symbols.len());
        call_offset = call_offset.saturating_add(calls.len());
        if !has_more_symbols && !has_more_calls {
            break;
        }
    }

    bundle.validate()?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_existing_symbol_index_as_observed_without_modifying_database() {
        let _guard = crate::storage::paths::TestDataDir::new("octopus-symbol-index");
        let workspace = _guard.path().join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        std::fs::write(
            workspace.join("lib.rs"),
            "fn target() {}\nfn caller() { target(); }\nstruct Bird {}\n",
        )
        .unwrap();

        crate::system::symbols::index(workspace.to_str().unwrap()).unwrap();
        let database = crate::storage::paths::data_file(crate::storage::paths::DB_SYMBOLS);
        let before = std::fs::read(&database).unwrap();
        let bundle = load_code_symbol_knowledge(workspace.to_str().unwrap()).unwrap();
        let after = std::fs::read(&database).unwrap();

        assert_eq!(before, after);
        assert!(!bundle.items.is_empty());
        assert!(bundle.items.iter().all(|item| {
            item.reliability == KnowledgeReliability::Observed
                && item.reference.source == KnowledgeSource::CodeSymbolIndex
        }));
        let content = bundle
            .items
            .iter()
            .map(|item| item.content.as_str())
            .collect::<String>();
        assert!(content.contains("target"));
        assert!(content.contains("caller"));
        assert!(content.contains("calls"));
        assert!(bundle.validate().is_ok());
    }

    #[test]
    fn does_not_create_a_missing_symbol_database() {
        let guard = crate::storage::paths::TestDataDir::new("octopus-symbol-index-missing");
        let workspace = guard.path().join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        let database = crate::storage::paths::data_file(crate::storage::paths::DB_SYMBOLS);

        assert!(!database.exists());
        assert!(load_code_symbol_knowledge(workspace.to_str().unwrap()).is_err());
        assert!(!database.exists());
    }
}
