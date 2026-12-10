//! Adaptador somente de leitura entre OctopusHAT, catálogo e Database Intelligence.
//!
//! O módulo não possui bancos, não gera documentação e não executa migrações.
//! Ele combina a declaração do catálogo com uma inspeção física atual, mantendo
//! fontes e níveis de confiabilidade separados.

use super::{
    KnowledgeBundle, KnowledgeItem, KnowledgeReference, KnowledgeReliability, KnowledgeSource,
    MAX_ITEM_CONTENT_BYTES,
};
use crate::storage::catalog::{DatabaseSpec, Lifecycle, DATABASES};
use std::path::Path;

fn catalog_item(spec: &DatabaseSpec) -> KnowledgeItem {
    let content = format!(
        "ID: {}\nArquivo declarado: {}\nResponsabilidade declarada: {}\nDados proprietários declarados: {}\nCiclo de vida: {}\nReconstruível: {}\nEscritores declarados: {}\nLeitores declarados: {}",
        spec.id,
        spec.file_name,
        spec.responsibility,
        spec.owns,
        lifecycle_label(spec.lifecycle),
        if spec.rebuildable { "sim (dados derivados)" } else { "não (preservar)" },
        spec.writer,
        spec.reader,
    );
    KnowledgeItem {
        id: format!("database-catalog:{}", spec.id),
        subject: format!("Contrato de catálogo do banco {}", spec.id),
        content,
        reliability: KnowledgeReliability::Documented,
        reference: KnowledgeReference {
            source: KnowledgeSource::DatabaseCatalog,
            reference_id: format!("src/storage/catalog.rs#{}", spec.id),
            path: Some("src/storage/catalog.rs".into()),
            revision: None,
        },
        tags: vec!["database".into(), "catalog".into(), spec.id.into()],
    }
}

fn lifecycle_label(value: Lifecycle) -> &'static str {
    match value {
        Lifecycle::Active => "active",
        Lifecycle::Planned => "planned",
        Lifecycle::PerWorkspace => "per_workspace",
        Lifecycle::Quarantine => "quarantine",
    }
}

/// Carrega o contrato de catálogo e tenta inspecionar o banco central indicado por seu ID.
///
/// Bancos por workspace exigem seleção explícita de workspace e serão tratados por outro
/// adaptador. Bancos planejados e em quarentena nunca são abertos por esta função.
pub fn load_database_knowledge(database_id: &str) -> Result<KnowledgeBundle, String> {
    let root = crate::storage::paths::data_dir();
    load_from_root(&root, database_id)
}

fn load_from_root(root: &Path, database_id: &str) -> Result<KnowledgeBundle, String> {
    let spec = DATABASES
        .iter()
        .find(|entry| entry.id == database_id)
        .ok_or_else(|| format!("Banco não encontrado no catálogo: {database_id}"))?;

    let mut bundle = KnowledgeBundle::default();
    bundle.push(catalog_item(spec))?;

    match spec.lifecycle {
        Lifecycle::Quarantine => {
            bundle.record_omission(format!(
                "Inspeção bloqueada: '{}' está em quarentena no catálogo.",
                spec.id
            ))?;
            return Ok(bundle);
        }
        Lifecycle::Planned => {
            bundle.record_omission(format!(
                "Inspeção indisponível: '{}' está planejado e não possui banco ativo declarado.",
                spec.id
            ))?;
            return Ok(bundle);
        }
        Lifecycle::PerWorkspace => {
            bundle.record_omission(format!(
                "Inspeção adiada: '{}' exige seleção explícita de workspace.",
                spec.id
            ))?;
            return Ok(bundle);
        }
        Lifecycle::Active => {}
    }

    // Os nomes vêm exclusivamente do catálogo compilado, nunca de um caminho fornecido
    // pelo chamador. A resolução canônica impede seguir symlinks para fora do diretório.
    let canonical_root = match root.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            bundle.record_omission(format!(
                "Diretório de bancos ainda não existe: {}",
                root.display()
            ))?;
            return Ok(bundle);
        }
        Err(error) => {
            return Err(format!(
                "Não foi possível resolver o diretório de bancos: {error}"
            ))
        }
    };

    let candidate = canonical_root.join(spec.file_name);
    let database_path = match candidate.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            bundle.record_omission(format!(
                "Banco declarado no catálogo, mas arquivo ausente: {}",
                candidate.display()
            ))?;
            return Ok(bundle);
        }
        Err(error) => {
            bundle.record_omission(format!(
                "Banco não pôde ser resolvido para inspeção: {} ({error})",
                candidate.display()
            ))?;
            return Ok(bundle);
        }
    };

    if !database_path.starts_with(&canonical_root) || !database_path.is_file() {
        bundle.record_omission(format!(
            "Caminho do banco inválido ou fora do diretório autorizado: {}",
            spec.file_name
        ))?;
        return Ok(bundle);
    }

    match crate::database_intelligence::inspect_database(&database_path) {
        Ok(report) => {
            if report.len() > MAX_ITEM_CONTENT_BYTES {
                bundle.record_omission(format!(
                    "Inspeção de '{}' excedeu 64 KiB; resultado não foi carregado no pacote.",
                    spec.id
                ))?;
            } else {
                bundle.push(KnowledgeItem {
                    id: format!("database-inspection:{}", spec.id),
                    subject: format!("Inspeção física observada do banco {}", spec.id),
                    content: report,
                    reliability: KnowledgeReliability::Observed,
                    reference: KnowledgeReference {
                        source: KnowledgeSource::DatabaseInspection,
                        reference_id: database_path.display().to_string(),
                        path: Some(database_path.display().to_string()),
                        revision: None,
                    },
                    tags: vec![
                        "database".into(),
                        "inspection".into(),
                        "sqlite".into(),
                        spec.id.into(),
                    ],
                })?;
            }
        }
        Err(error) => {
            bundle.record_omission(format!("Inspeção de '{}' não concluída: {error}", spec.id))?;
        }
    }

    bundle.validate()?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::fs;

    fn temporary_root(label: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "grifo-octopus-db-inspection-{}-{label}",
            std::process::id()
        ))
    }

    #[test]
    fn unknown_database_is_rejected() {
        let root = temporary_root("unknown");
        assert!(load_from_root(&root, "not-in-catalog").is_err());
    }

    #[test]
    fn quarantine_database_is_never_opened() {
        let root = temporary_root("quarantine");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Connection::open(root.join("grifo.sqlite3")).unwrap();

        let bundle = load_from_root(&root, "grifo-core").unwrap();
        assert_eq!(bundle.items.len(), 1);
        assert_eq!(
            bundle.items[0].reliability,
            KnowledgeReliability::Documented
        );
        assert!(bundle
            .omitted_reasons
            .iter()
            .any(|reason| reason.contains("quarentena")));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn missing_active_database_is_reported() {
        let root = temporary_root("missing");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();

        let bundle = load_from_root(&root, "conversation-memory").unwrap();
        assert_eq!(bundle.items.len(), 1);
        assert!(bundle
            .omitted_reasons
            .iter()
            .any(|reason| reason.contains("ausente")));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn active_database_inspection_is_observed_and_read_only() {
        let root = temporary_root("observed");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join("memory.sqlite3");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE sample(id INTEGER PRIMARY KEY, value TEXT NOT NULL);
             PRAGMA user_version=1;",
            )
            .unwrap();
        drop(connection);
        let before = fs::read(&path).unwrap();

        let bundle = load_from_root(&root, "conversation-memory").unwrap();
        let observed = bundle
            .items
            .iter()
            .find(|item| item.reference.source == KnowledgeSource::DatabaseInspection)
            .unwrap();

        assert_eq!(observed.reliability, KnowledgeReliability::Observed);
        assert!(observed.content.contains("sample"));
        assert_eq!(before, fs::read(&path).unwrap());
        assert!(bundle.validate().is_ok());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn per_workspace_database_requires_explicit_workspace_selection() {
        let root = temporary_root("workspace");
        let bundle = load_from_root(&root, "trees").unwrap();
        assert_eq!(bundle.items.len(), 1);
        assert!(bundle
            .omitted_reasons
            .iter()
            .any(|reason| reason.contains("workspace")));
    }
}
