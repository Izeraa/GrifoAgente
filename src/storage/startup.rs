//! Inicialização do armazenamento local.
//!
//! Bancos antigos são preservados no local original. A inicialização nunca os move, copia,
//! migra, renomeia ou apaga. Novos bancos são criados pelos módulos proprietários em
//! Database/ usando schemas versionados. A quarentena em Database/bkp é uma operação separada,
//! explícita e segura; não é executada automaticamente no startup.

use crate::storage::paths;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static DEGRADED: AtomicBool = AtomicBool::new(false);

/// Mantido para compatibilidade com consumidores do estado de startup.
/// A política atual não entra em modo degradado por encontrar bancos legados.
pub fn is_degraded() -> bool {
    DEGRADED.load(Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MigrationDecision {
    NothingPending,
    /// Bancos/arquivos legados encontrados; foram deixados intactos no local original.
    LegacyPreserved(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct StartupReport {
    pub pending: Vec<String>,
    pub decision: MigrationDecision,
}

impl StartupReport {
    pub fn degraded(&self) -> bool {
        false
    }

    pub fn summary(&self) -> String {
        match &self.decision {
            MigrationDecision::NothingPending => {
                "Armazenamento: nenhuma migração automática; instalação pronta.".to_string()
            }
            MigrationDecision::LegacyPreserved(items) => {
                let mut lines = vec![
                    "Armazenamento: bancos antigos encontrados e preservados sem migração automática."
                        .to_string(),
                    "Novos schemas serão criados separadamente em Database/.".to_string(),
                ];
                for item in items {
                    lines.push(format!("  preservado: {item}"));
                }
                lines.join("\n")
            }
        }
    }
}

/// Núcleo testável: cria somente o diretório de dados novo e reporta caminhos legados.
/// Não abre, copia, move, migra ou apaga arquivos legados.
pub(crate) fn run_in(data: &Path, legacy: &Path, _now: u64) -> io::Result<StartupReport> {
    let pending = paths::pending_migrations(data, legacy);
    paths::prepare_in(data)?;
    let decision = if pending.is_empty() {
        MigrationDecision::NothingPending
    } else {
        MigrationDecision::LegacyPreserved(pending.clone())
    };
    Ok(StartupReport { pending, decision })
}

/// Prepara o armazenamento sem tocar em bancos antigos.
pub fn run() -> io::Result<StartupReport> {
    let report = run_in(&paths::data_dir(), &paths::legacy_data_dir(), 0)?;
    DEGRADED.store(false, Ordering::Relaxed);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::paths::{TestDataDir, DB_MAIN};
    use std::fs;
    use std::path::PathBuf;

    fn layout(scratch: &TestDataDir) -> (PathBuf, PathBuf) {
        let legacy = scratch.path().join("legacy");
        fs::create_dir_all(&legacy).unwrap();
        (scratch.path().join("data"), legacy)
    }

    #[test]
    fn fresh_install_creates_only_the_new_data_directory() {
        let scratch = TestDataDir::new("startup-fresh");
        let (data, legacy) = layout(&scratch);
        let result = run_in(&data, &legacy, 1).unwrap();
        assert_eq!(result.decision, MigrationDecision::NothingPending);
        assert!(data.is_dir());
        assert!(result.pending.is_empty());
    }

    #[test]
    fn legacy_database_is_reported_but_never_moved_or_modified() {
        let scratch = TestDataDir::new("startup-preserve-db");
        let (data, legacy) = layout(&scratch);
        fs::write(legacy.join(DB_MAIN), b"legacy database bytes").unwrap();
        let before = fs::read(legacy.join(DB_MAIN)).unwrap();

        let result = run_in(&data, &legacy, 2).unwrap();

        assert!(matches!(
            result.decision,
            MigrationDecision::LegacyPreserved(_)
        ));
        assert!(result.summary().contains("preservados"));
        assert_eq!(fs::read(legacy.join(DB_MAIN)).unwrap(), before);
        assert!(!data.join(DB_MAIN).exists());
    }

    #[test]
    fn legacy_tree_and_config_remain_in_place() {
        let scratch = TestDataDir::new("startup-preserve-tree");
        let (data, legacy) = layout(&scratch);
        fs::create_dir_all(legacy.join("trees")).unwrap();
        fs::write(legacy.join("trees/Projeto.sqlite"), b"tree bytes").unwrap();
        fs::write(legacy.join("grifo-config.json"), b"config bytes").unwrap();

        let result = run_in(&data, &legacy, 3).unwrap();

        assert!(!result.pending.is_empty());
        assert_eq!(
            fs::read(legacy.join("trees/Projeto.sqlite")).unwrap(),
            b"tree bytes"
        );
        assert_eq!(
            fs::read(legacy.join("grifo-config.json")).unwrap(),
            b"config bytes"
        );
        assert!(!data.join("trees/Projeto.sqlite").exists());
        assert!(!data.join("grifo-config.json").exists());
    }
}
