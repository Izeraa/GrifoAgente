//! Inicialização do armazenamento local.
//!
//! Política (decisão do mantenedor):
//!
//! | Situação                                     | Comportamento                              |
//! |----------------------------------------------|--------------------------------------------|
//! | Instalação nova, sem bancos                  | inicialização normal, sem backup           |
//! | Sem migração pendente                        | inicialização normal, sem backup           |
//! | Migração pendente + backup completo/verificado | migração executada                       |
//! | Migração pendente + backup falhou            | migração NÃO executada (modo degradado)    |
//! | Migração pendente + backup incompleto        | migração NÃO executada (modo degradado)    |
//!
//! O backup só é feito quando há migração pendente; não roda a cada inicialização. A permissão
//! para migrar vem exclusivamente de `BackupReport::is_safe_to_migrate()`, e `paths::prepare_in`
//! (a única função que migra) só é visível dentro de `storage`, então este é o único caminho.
//!
//! Modo degradado: o Grifo continua abrindo, mas nada é movido ou alterado e os bancos SQLite não
//! são inicializados no começo. Limitação conhecida: sem uma função central de conexão, uma
//! requisição que abra um banco depois da partida ainda pode criar um banco novo e vazio no
//! diretório de dados, e isso faria uma migração futura parecer desnecessária (destino já
//! existe). Os dados antigos continuam intactos onde estavam. O acompanhamento correto é uma
//! conexão central que respeite `is_degraded()` (junto com M2).

use crate::storage::backup::{self, BackupReport};
use crate::storage::paths;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static DEGRADED: AtomicBool = AtomicBool::new(false);

/// Verdadeiro quando uma migração pendente foi bloqueada nesta execução.
pub fn is_degraded() -> bool {
    DEGRADED.load(Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MigrationDecision {
    /// Nada a migrar (instalação nova ou já migrada). Nenhum backup é necessário.
    NothingPending,
    /// Há migração pendente e existe backup completo e verificado (ou não havia bancos).
    Allowed,
    /// Há migração pendente, mas não há backup seguro. A migração não deve ser executada.
    Blocked(String),
}

/// Decisão pura, sem efeitos colaterais: é aqui que a política da tabela acima vive.
pub fn decide(pending: &[String], backup: Option<&BackupReport>) -> MigrationDecision {
    if pending.is_empty() {
        return MigrationDecision::NothingPending;
    }
    match backup {
        Some(report) if report.is_safe_to_migrate() => MigrationDecision::Allowed,
        Some(_) => MigrationDecision::Blocked(
            "o backup não foi concluído e verificado para todos os bancos".to_string(),
        ),
        None => MigrationDecision::Blocked("nenhum backup foi realizado".to_string()),
    }
}

#[derive(Clone, Debug)]
pub struct StartupReport {
    pub pending: Vec<String>,
    /// Presente somente quando havia migração pendente.
    pub backup: Option<BackupReport>,
    pub decision: MigrationDecision,
}

impl StartupReport {
    pub fn degraded(&self) -> bool {
        matches!(self.decision, MigrationDecision::Blocked(_))
    }

    pub fn summary(&self) -> String {
        let mut lines = Vec::new();
        match &self.decision {
            MigrationDecision::NothingPending => {
                lines.push("Armazenamento: nenhuma migração pendente.".to_string());
            }
            MigrationDecision::Allowed => lines.push(format!(
                "Armazenamento: {} migração(ões) pendente(s) executada(s) após backup verificado.",
                self.pending.len()
            )),
            MigrationDecision::Blocked(reason) => {
                lines.push(
                    "MODO DEGRADADO: migração de dados BLOQUEADA; nada foi movido ou alterado."
                        .to_string(),
                );
                lines.push(format!("  motivo: {reason}"));
                for item in &self.pending {
                    lines.push(format!("  pendente: {item}"));
                }
                lines.push(
                    "  Corrija o problema do backup e reinicie. Os dados antigos continuam onde \
                     estavam."
                        .to_string(),
                );
            }
        }
        if let Some(backup) = &self.backup {
            lines.push(backup.summary());
        }
        lines.join("\n")
    }
}

/// Núcleo testável: diretórios explícitos e relógio injetado.
pub(crate) fn run_in(data: &Path, legacy: &Path, now: u64) -> io::Result<StartupReport> {
    let pending = paths::pending_migrations(data, legacy);
    let backup = if pending.is_empty() {
        None
    } else {
        Some(backup::run_pre_migration_backup(data, legacy, now))
    };
    let decision = decide(&pending, backup.as_ref());
    let allow_migrations = !matches!(decision, MigrationDecision::Blocked(_));
    paths::prepare_in(data, legacy, allow_migrations)?;
    Ok(StartupReport {
        pending,
        backup,
        decision,
    })
}

/// Prepara o armazenamento na inicialização do Grifo. Substitui o antigo `paths::prepare()`.
pub fn run() -> io::Result<StartupReport> {
    let report = run_in(&paths::data_dir(), &paths::legacy_data_dir(), backup::now_secs())?;
    DEGRADED.store(report.degraded(), Ordering::Relaxed);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::backup::{BackupEntry, EntryStatus};
    use crate::storage::paths::{TestDataDir, DB_MAIN};
    use rusqlite::{Connection, OpenFlags};
    use std::fs;
    use std::path::PathBuf;

    const NOON: u64 = 1_700_000_000;
    const SET: &str = "20231114T221320Z";

    fn make_db(path: &Path, rows: i64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(path).unwrap();
        conn.execute_batch("CREATE TABLE t(x INTEGER)").unwrap();
        for index in 0..rows {
            conn.execute("INSERT INTO t(x) VALUES (?1)", [index])
                .unwrap();
        }
    }

    fn count_rows(path: &Path) -> i64 {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        conn.query_row("SELECT count(*) FROM t", [], |row| row.get(0))
            .unwrap()
    }

    fn layout(scratch: &TestDataDir) -> (PathBuf, PathBuf) {
        let legacy = scratch.path().join("legacy");
        fs::create_dir_all(&legacy).unwrap();
        (scratch.path().join("data"), legacy)
    }

    fn verified(label: &str) -> BackupEntry {
        BackupEntry {
            label: label.to_string(),
            status: EntryStatus::Verified,
            size_bytes: 1,
            captured_utc: String::new(),
        }
    }

    fn failed(label: &str) -> BackupEntry {
        BackupEntry {
            label: label.to_string(),
            status: EntryStatus::Failed("falhou".to_string()),
            size_bytes: 0,
            captured_utc: String::new(),
        }
    }

    fn report(entries: Vec<BackupEntry>) -> BackupReport {
        BackupReport {
            directory: Some(PathBuf::from("backups/x")),
            entries,
            ..Default::default()
        }
    }

    #[test]
    fn decision_follows_the_policy_table() {
        let none: Vec<String> = Vec::new();
        let pending = vec!["grifo: a -> b".to_string()];
        let complete = report(vec![verified("a"), verified("b")]);
        let all_failed = report(vec![failed("a")]);
        let incomplete = report(vec![verified("a"), failed("b")]);
        let errored = BackupReport {
            error: Some("sem espaço".to_string()),
            ..Default::default()
        };
        let nothing = BackupReport {
            nothing_to_back_up: true,
            ..Default::default()
        };

        // Instalação nova ou sem migração pendente: nunca bloqueia, com ou sem backup.
        assert_eq!(decide(&none, None), MigrationDecision::NothingPending);
        assert_eq!(decide(&none, Some(&all_failed)), MigrationDecision::NothingPending);
        // Migração pendente + backup verificado (ou nada a copiar): autorizada.
        assert_eq!(decide(&pending, Some(&complete)), MigrationDecision::Allowed);
        assert_eq!(decide(&pending, Some(&nothing)), MigrationDecision::Allowed);
        // Migração pendente + backup falho, incompleto, com erro ou ausente: bloqueada.
        for bad in [Some(&all_failed), Some(&incomplete), Some(&errored), None] {
            assert!(
                matches!(decide(&pending, bad), MigrationDecision::Blocked(_)),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn fresh_install_starts_normally_and_creates_no_backup() {
        let scratch = TestDataDir::new("startup-fresh");
        let (data, legacy) = layout(&scratch);

        let result = run_in(&data, &legacy, NOON).unwrap();

        assert_eq!(result.decision, MigrationDecision::NothingPending);
        assert!(result.backup.is_none());
        assert!(!result.degraded());
        assert!(data.is_dir());
        assert!(!data.join("backups").exists());
    }

    #[test]
    fn existing_install_without_pending_migration_does_not_back_up_again() {
        let scratch = TestDataDir::new("startup-installed");
        let (data, legacy) = layout(&scratch);
        make_db(&data.join(DB_MAIN), 7);
        make_db(&legacy.join(DB_MAIN), 2); // banco solto da raiz: não é migração (destino existe)
        let data_before = fs::read(data.join(DB_MAIN)).unwrap();
        let stray_before = fs::read(legacy.join(DB_MAIN)).unwrap();

        let result = run_in(&data, &legacy, NOON).unwrap();

        assert_eq!(result.decision, MigrationDecision::NothingPending);
        assert!(result.backup.is_none(), "não deve haver backup sem migração pendente");
        assert!(!data.join("backups").exists());
        assert_eq!(fs::read(data.join(DB_MAIN)).unwrap(), data_before);
        assert_eq!(fs::read(legacy.join(DB_MAIN)).unwrap(), stray_before);
    }

    #[test]
    fn pending_migration_runs_only_after_a_verified_backup() {
        let scratch = TestDataDir::new("startup-migrate");
        let (data, legacy) = layout(&scratch);
        make_db(&legacy.join(DB_MAIN), 5);
        fs::write(legacy.join("grifo-config.json"), b"config-antiga").unwrap();

        let result = run_in(&data, &legacy, NOON).unwrap();

        assert_eq!(result.decision, MigrationDecision::Allowed, "{}", result.summary());
        assert!(!result.degraded());
        let backup = result.backup.as_ref().unwrap();
        assert!(backup.is_complete(), "{}", backup.summary());
        // A cópia do banco antigo existe, foi feita antes de mover, e tem os dados.
        let copy = data
            .join("backups")
            .join(SET)
            .join("legacy-root")
            .join(DB_MAIN);
        assert_eq!(count_rows(&copy), 5);
        // A migração anterior continua funcionando, agora depois do backup.
        assert_eq!(count_rows(&data.join(DB_MAIN)), 5);
        assert!(!legacy.join(DB_MAIN).exists());
        assert_eq!(
            fs::read(data.join("grifo-config.json")).unwrap(),
            b"config-antiga"
        );
    }

    #[test]
    fn failed_backup_blocks_migration_and_moves_nothing() {
        let scratch = TestDataDir::new("startup-blocked");
        let (data, legacy) = layout(&scratch);
        fs::write(legacy.join(DB_MAIN), b"isto nao e um banco sqlite ".repeat(200)).unwrap();
        fs::write(legacy.join("grifo-config.json"), b"config-antiga").unwrap();
        let db_before = fs::read(legacy.join(DB_MAIN)).unwrap();

        let result = run_in(&data, &legacy, NOON).unwrap();

        assert!(matches!(result.decision, MigrationDecision::Blocked(_)));
        assert!(result.degraded());
        assert!(result.summary().contains("MODO DEGRADADO"));
        assert_eq!(fs::read(legacy.join(DB_MAIN)).unwrap(), db_before);
        assert_eq!(
            fs::read(legacy.join("grifo-config.json")).unwrap(),
            b"config-antiga"
        );
        assert!(!data.join(DB_MAIN).exists());
        assert!(!data.join("grifo-config.json").exists());
        assert!(data.join("backups").join(SET).join("INCOMPLETO.txt").is_file());
    }

    #[test]
    fn unwritable_backup_location_blocks_migration() {
        let scratch = TestDataDir::new("startup-unwritable");
        let (data, legacy) = layout(&scratch);
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("backups"), b"sou um arquivo, nao uma pasta").unwrap();
        make_db(&legacy.join(DB_MAIN), 3);
        let db_before = fs::read(legacy.join(DB_MAIN)).unwrap();

        let result = run_in(&data, &legacy, NOON).unwrap();

        assert!(matches!(result.decision, MigrationDecision::Blocked(_)));
        assert!(result.backup.as_ref().unwrap().error.is_some());
        assert_eq!(fs::read(legacy.join(DB_MAIN)).unwrap(), db_before);
        assert!(!data.join(DB_MAIN).exists());
    }

    #[test]
    fn blocked_migration_succeeds_on_retry_once_the_backup_works() {
        let scratch = TestDataDir::new("startup-retry");
        let (data, legacy) = layout(&scratch);
        fs::write(legacy.join(DB_MAIN), b"isto nao e um banco sqlite ".repeat(200)).unwrap();
        let first = run_in(&data, &legacy, NOON).unwrap();
        assert!(first.degraded());

        fs::remove_file(legacy.join(DB_MAIN)).unwrap();
        make_db(&legacy.join(DB_MAIN), 4);
        let second = run_in(&data, &legacy, NOON + 60).unwrap();

        assert_eq!(second.decision, MigrationDecision::Allowed, "{}", second.summary());
        assert_eq!(count_rows(&data.join(DB_MAIN)), 4);
        assert!(!legacy.join(DB_MAIN).exists());
    }
}
