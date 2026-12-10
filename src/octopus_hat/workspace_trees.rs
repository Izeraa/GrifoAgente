//! Adaptador de leitura das árvores por workspace para o OctopusHAT.
//!
//! A propriedade do schema e das consultas continua em tree.rs. Este módulo apenas
//! transforma a resposta pública de leitura em conhecimento com proveniência explícita.

use super::{
    KnowledgeBundle, KnowledgeItem, KnowledgeReference, KnowledgeReliability, KnowledgeSource,
    MAX_BUNDLE_ITEMS, MAX_ITEM_CONTENT_BYTES,
};
use serde_json::Value;
use std::path::PathBuf;

fn tree_file_name(name: &str) -> String {
    format!("{name}.{}", crate::storage::paths::TREE_EXTENSION)
}

fn tree_path(name: &str) -> PathBuf {
    crate::storage::paths::trees_dir().join(tree_file_name(name))
}

/// Carrega uma árvore específica usando exclusivamente a API read-only de tree.rs.
pub fn load_workspace_tree_knowledge(name: &str) -> Result<KnowledgeBundle, String> {
    if !crate::system::tree::valid(name) {
        return Err("Nome de workspace inválido para consulta da árvore.".into());
    }

    // A API proprietária continua responsável pelo schema e pela consulta. Antes de
    // chamá-la, este adaptador garante que o arquivo não é um symlink para fora de trees/.
    let root = crate::storage::paths::trees_dir();
    let canonical_root = match root.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!(
                "A árvore '{name}' não existe: nenhuma árvore foi criada ainda."
            ));
        }
        Err(error) => return Err(format!("Diretório de árvores indisponível: {error}")),
    };
    let candidate = root.join(tree_file_name(name));
    let canonical_file = match candidate.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("A árvore '{name}' não existe."));
        }
        Err(error) => return Err(format!("Árvore '{name}' indisponível: {error}")),
    };
    if !canonical_file.starts_with(&canonical_root) || !canonical_file.is_file() {
        return Err("O caminho da árvore está fora do diretório autorizado.".into());
    }

    let graph = crate::system::tree::load(name)?;
    let content = serde_json::to_string_pretty(&graph)
        .map_err(|error| format!("Não foi possível serializar a árvore '{name}': {error}"))?;

    let mut bundle = KnowledgeBundle::default();
    if content.len() > MAX_ITEM_CONTENT_BYTES {
        bundle.record_omission(format!(
            "Árvore '{name}' excede 64 KiB; não foi incluída integralmente no pacote."
        ))?;
        return Ok(bundle);
    }

    bundle.push(KnowledgeItem {
        id: format!("workspace-tree:{name}"),
        subject: format!("Árvore estrutural e lógica do workspace '{name}'"),
        content,
        reliability: KnowledgeReliability::Observed,
        reference: KnowledgeReference {
            source: KnowledgeSource::ProjectTree,
            reference_id: format!("Database/trees/{}", tree_file_name(name)),
            path: Some(tree_path(name).display().to_string()),
            revision: None,
        },
        tags: vec![
            "workspace".into(),
            "tree".into(),
            "nodes".into(),
            "arrows".into(),
            "functions".into(),
        ],
    })?;
    bundle.validate()?;
    Ok(bundle)
}

/// Descobre as árvores existentes pela API do módulo proprietário e carrega até o limite
/// do pacote. Falhas individuais são registradas sem interromper as demais consultas.
pub fn load_all_workspace_tree_knowledge() -> Result<KnowledgeBundle, String> {
    let listing = crate::system::tree::list()?;
    let names = listing
        .get("trees")
        .and_then(Value::as_array)
        .ok_or_else(|| "A API de árvores retornou uma lista inválida.".to_string())?;

    let mut bundle = KnowledgeBundle::default();
    for value in names {
        let Some(name) = value.as_str() else {
            bundle.record_omission("Entrada de árvore ignorada: nome não textual.")?;
            continue;
        };

        if bundle.items.len() >= MAX_BUNDLE_ITEMS {
            bundle.record_omission(format!(
                "Limite de {MAX_BUNDLE_ITEMS} árvores atingido; as demais não foram consultadas."
            ))?;
            break;
        }

        match load_workspace_tree_knowledge(name) {
            Ok(knowledge) => {
                for item in knowledge.items {
                    if let Err(error) = bundle.push(item) {
                        bundle.record_omission(format!(
                            "Árvore '{name}' não adicionada ao pacote: {error}"
                        ))?;
                    }
                }
                for reason in knowledge.omitted_reasons {
                    bundle.record_omission(reason)?;
                }
            }
            Err(error) => {
                bundle
                    .record_omission(format!("Árvore '{name}' não pôde ser consultada: {error}"))?;
            }
        }
    }

    bundle.validate()?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_workspace_name() {
        assert!(load_workspace_tree_knowledge("../escape").is_err());
    }

    #[test]
    fn loads_existing_tree_through_owner_module_as_observed() {
        let _guard = crate::storage::paths::TestDataDir::new("octopus-tree-adapter");
        crate::system::tree::create("Projeto Teste").unwrap();

        let bundle = load_workspace_tree_knowledge("Projeto Teste").unwrap();
        assert_eq!(bundle.items.len(), 1);
        let item = &bundle.items[0];
        assert_eq!(item.reliability, KnowledgeReliability::Observed);
        assert_eq!(item.reference.source, KnowledgeSource::ProjectTree);
        assert!(item.content.contains("\"nodes\""));
        assert!(item.content.contains("\"arrows\""));
        assert!(bundle.validate().is_ok());
    }

    #[test]
    fn reports_missing_tree_without_inventing_knowledge() {
        let _guard = crate::storage::paths::TestDataDir::new("octopus-tree-missing");
        let bundle = load_workspace_tree_knowledge("Projeto Ausente").unwrap_err();
        assert!(bundle.contains("não existe"), "{bundle}");
    }
}
