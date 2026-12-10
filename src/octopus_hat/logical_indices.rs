//! Adaptador dos índices lógicos § para o OctopusHAT.
//!
//! indices.rs permanece proprietário do schema, das regras e das consultas. Este
//! adaptador consome exclusivamente sua API paginada estritamente read-only.

use super::{
    KnowledgeBundle, KnowledgeItem, KnowledgeReference, KnowledgeReliability, KnowledgeSource,
    MAX_BUNDLE_CONTENT_BYTES, MAX_BUNDLE_ITEMS, MAX_ITEM_CONTENT_BYTES,
};
use serde_json::Value;

const PAGE_SIZE: usize = 64;

/// Carrega os índices lógicos registrados, mantendo cada índice como unidade de conhecimento.
/// O banco é consultado por indices::knowledge_snapshot, que não inicializa nem grava.
pub fn load_logical_index_knowledge() -> Result<KnowledgeBundle, String> {
    let mut bundle = KnowledgeBundle::default();
    let mut offset = 0usize;

    loop {
        let snapshot = crate::indices::knowledge_snapshot(offset, PAGE_SIZE)?;
        let indices = snapshot
            .get("indices")
            .and_then(Value::as_array)
            .ok_or_else(|| "A API de índices lógicos retornou uma página inválida.".to_string())?;
        let has_more = snapshot
            .get("has_more")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        for index in indices {
            if bundle.items.len() >= MAX_BUNDLE_ITEMS {
                bundle.record_omission(format!(
                    "Há mais índices lógicos após o limite de {MAX_BUNDLE_ITEMS} itens; os demais não foram consultados."
                ))?;
                bundle.validate()?;
                return Ok(bundle);
            }

            let project = index.get("project").and_then(Value::as_str).unwrap_or("?");
            let code = index.get("code").and_then(Value::as_str).unwrap_or("?");
            let name = index.get("name").and_then(Value::as_str).unwrap_or("?");
            let content = serde_json::to_string_pretty(index).map_err(|error| {
                format!("Não foi possível serializar o índice § {code}: {error}")
            })?;

            if content.len() > MAX_ITEM_CONTENT_BYTES {
                bundle.record_omission(format!(
                    "Índice § {code} do projeto '{project}' excede 64 KiB e foi omitido integralmente."
                ))?;
                continue;
            }

            let id = format!("logical-index:{}:{}", project, code);
            let item = KnowledgeItem {
                id,
                subject: format!("Índice lógico § {code} — {name} ({project})"),
                content,
                reliability: KnowledgeReliability::Observed,
                reference: KnowledgeReference {
                    source: KnowledgeSource::LogicalIndex,
                    reference_id: format!("Database/logical_indices.sqlite3#{project}:{code}"),
                    path: Some(
                        crate::storage::paths::data_file(crate::storage::paths::DB_LOGICAL_INDICES)
                            .display()
                            .to_string(),
                    ),
                    revision: None,
                },
                tags: vec![
                    "logical-index".into(),
                    "project".into(),
                    "classification".into(),
                    "files".into(),
                    "tree-nodes".into(),
                    "relations".into(),
                ],
            };

            if let Err(error) = bundle.push(item) {
                bundle.record_omission(format!(
                    "Índice § {code} do projeto '{project}' não coube no pacote: {error}"
                ))?;
                bundle.validate()?;
                return Ok(bundle);
            }

            let total: usize = bundle.items.iter().map(|item| item.content.len()).sum();
            if total >= MAX_BUNDLE_CONTENT_BYTES {
                if has_more {
                    bundle.record_omission(
                        "Limite agregado de 1 MiB atingido; páginas restantes não foram consultadas."
                    )?;
                }
                bundle.validate()?;
                return Ok(bundle);
            }
        }

        if !has_more {
            break;
        }
        offset = offset.saturating_add(indices.len());
        if indices.is_empty() {
            bundle.record_omission(
                "A paginação dos índices lógicos informou continuidade sem retornar registros.",
            )?;
            break;
        }
    }

    bundle.validate()?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indices::IndexUpsertInput;

    #[test]
    fn loads_logical_indices_as_observed_without_changing_database_bytes() {
        let _guard = crate::storage::paths::TestDataDir::new("octopus-logical-indexes");
        crate::indices::upsert(IndexUpsertInput {
            project: "Projeto Demo".into(),
            code: "1.2.0".into(),
            name: "Creator".into(),
            classification: "system".into(),
            description: "Área de criação".into(),
        })
        .unwrap();

        let path = crate::storage::paths::data_file(crate::storage::paths::DB_LOGICAL_INDICES);
        let before = std::fs::read(&path).unwrap();
        let bundle = load_logical_index_knowledge().unwrap();
        let after = std::fs::read(&path).unwrap();

        assert_eq!(before, after);
        assert_eq!(bundle.items.len(), 1);
        let item = &bundle.items[0];
        assert_eq!(item.reliability, KnowledgeReliability::Observed);
        assert_eq!(item.reference.source, KnowledgeSource::LogicalIndex);
        assert!(item.content.contains("1.2.0"));
        assert!(item.content.contains("Projeto Demo"));
        assert!(bundle.validate().is_ok());
    }

    #[test]
    fn does_not_create_a_missing_logical_index_database() {
        let _guard = crate::storage::paths::TestDataDir::new("octopus-logical-indexes-missing");
        let path = crate::storage::paths::data_file(crate::storage::paths::DB_LOGICAL_INDICES);
        assert!(!path.exists());
        assert!(load_logical_index_knowledge().is_err());
        assert!(!path.exists());
    }
}
