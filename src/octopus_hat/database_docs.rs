//! Leitura somente de leitura da documentação dos bancos centrais.
//!
//! Este adaptador não abre SQLite, não altera arquivos e não trata documentação como
//! observação atual. Ele transforma os três TXT documentais de um banco em itens
//! Documented do OctopusHAT, preservando a referência de cada arquivo.

use super::{
    KnowledgeBundle, KnowledgeItem, KnowledgeReference, KnowledgeReliability, KnowledgeSource,
    MAX_ITEM_CONTENT_BYTES,
};
use std::fs;
use std::path::{Path, PathBuf};

const DOCUMENT_SUFFIXES: [(&str, &str); 3] = [
    ("sql", "+sql.txt"),
    ("rules", "+regras.txt"),
    ("functions", "+FUNCOES.txt"),
];

/// Carrega os três documentos de um banco central a partir de
/// docs/verdades/Database/<database_key>+*.txt.
///
/// database_key aceita apenas letras ASCII, números, hífen e sublinhado.
/// A função não percorre diretórios nem aceita caminhos fornecidos pelo chamador.
pub fn load_database_documentation(database_key: &str) -> Result<KnowledgeBundle, String> {
    validate_database_key(database_key)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/verdades/Database");
    load_from_root(&root, database_key)
}

fn validate_database_key(database_key: &str) -> Result<(), String> {
    if database_key.is_empty()
        || database_key.len() > 128
        || !database_key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err("Identificador de banco inválido; use apenas letras ASCII, números, hífen e sublinhado.".into());
    }
    Ok(())
}

fn load_from_root(root: &Path, database_key: &str) -> Result<KnowledgeBundle, String> {
    validate_database_key(database_key)?;
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("Diretório de documentação indisponível: {error}"))?;
    let mut bundle = KnowledgeBundle::default();

    for (kind, suffix) in DOCUMENT_SUFFIXES {
        let file_name = format!("{database_key}{suffix}");
        let candidate: PathBuf = canonical_root.join(&file_name);
        let canonical_file = match candidate.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                bundle.record_omission(format!(
                    "Documento ausente: docs/verdades/Database/{file_name}"
                ))?;
                continue;
            }
            Err(error) => {
                return Err(format!("Não foi possível resolver {file_name}: {error}"));
            }
        };

        if !canonical_file.starts_with(&canonical_root) {
            return Err(format!("Documento fora da raiz permitida: {file_name}"));
        }

        let metadata = fs::metadata(&canonical_file)
            .map_err(|error| format!("Não foi possível consultar {file_name}: {error}"))?;
        if !metadata.is_file() {
            bundle.record_omission(format!(
                "O caminho não é um arquivo regular: docs/verdades/Database/{file_name}"
            ))?;
            continue;
        }
        if metadata.len() > MAX_ITEM_CONTENT_BYTES as u64 {
            bundle.record_omission(format!(
                "Documento excede 64 KiB e não foi carregado: docs/verdades/Database/{file_name}"
            ))?;
            continue;
        }

        let content = fs::read_to_string(&canonical_file)
            .map_err(|error| format!("Não foi possível ler {file_name} como UTF-8: {error}"))?;
        let relative_path = format!("docs/verdades/Database/{file_name}");
        let item = KnowledgeItem {
            id: format!("database:{database_key}:{kind}"),
            subject: format!("Documentação {kind} do banco {database_key}"),
            content,
            reliability: KnowledgeReliability::Documented,
            reference: KnowledgeReference {
                source: KnowledgeSource::DatabaseDocumentation,
                reference_id: relative_path.clone(),
                path: Some(relative_path),
                revision: None,
            },
            tags: vec![
                "database".into(),
                "documentation".into(),
                database_key.into(),
                kind.into(),
            ],
        };
        bundle.push(item)?;
    }

    bundle.validate()?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "grifo-octopus-db-docs-{}-{label}",
            std::process::id()
        ))
    }

    #[test]
    fn rejects_path_traversal_in_database_key() {
        assert!(validate_database_key("../memory").is_err());
        assert!(validate_database_key("trees/memory").is_err());
        assert!(validate_database_key("memory").is_ok());
    }

    #[test]
    fn loads_documentation_as_documented_not_observed() {
        let root = temporary_root("complete");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("memory+sql.txt"),
            "CREATE TABLE chat_history (...);",
        )
        .unwrap();
        fs::write(
            root.join("memory+regras.txt"),
            "Responsabilidade declarada: histórico.",
        )
        .unwrap();
        fs::write(root.join("memory+FUNCOES.txt"), "database.rs grava e lê.").unwrap();

        let bundle = load_from_root(&root, "memory").unwrap();
        assert_eq!(bundle.items.len(), 3);
        assert!(bundle.omitted_reasons.is_empty());
        assert!(bundle.items.iter().all(|item| {
            item.reliability == KnowledgeReliability::Documented
                && item.reference.source == KnowledgeSource::DatabaseDocumentation
        }));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn missing_document_is_reported_without_inventing_content() {
        let root = temporary_root("partial");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("memory+sql.txt"),
            "CREATE TABLE chat_history (...);",
        )
        .unwrap();

        let bundle = load_from_root(&root, "memory").unwrap();
        assert_eq!(bundle.items.len(), 1);
        assert_eq!(bundle.omitted_reasons.len(), 2);
        assert!(bundle.validate().is_ok());
        let _ = fs::remove_dir_all(root);
    }
}
