//! Backup verificável dos bancos SQLite do Grifo, feito ANTES de uma migração pendente.
//!
//! Quando roda: somente quando `storage::startup` detecta uma migração pendente. Não roda a cada
//! inicialização. Uma estratégia de backups periódicos é separada e não faz parte deste módulo.
//!
//! Garantias:
//! - Os bancos originais são abertos SOMENTE para leitura. Nada é movido, reescrito ou removido.
//!   (Nuance do SQLite: ao ler um banco em modo WAL, ele pode criar arquivos auxiliares `-wal` e
//!   `-shm` vazios ao lado do original. O arquivo principal não muda.)
//! - Cada banco é copiado com `VACUUM INTO`: um instantâneo transacional **daquele banco**, que
//!   também inclui dados ainda no WAL.
//! - Cada cópia é verificada: o arquivo existe, não está vazio, `PRAGMA integrity_check` devolve
//!   `ok` e a quantidade de objetos do esquema confere com a do original.
//!
//! O que este módulo NÃO garante:
//! - Consistência entre bancos. Os bancos são copiados em sequência, um de cada vez. O conjunto
//!   NÃO representa um único instante lógico e não é uma transação global. O `MANIFEST.txt`
//!   registra quando cada banco foi copiado. No momento do backup de inicialização este processo
//!   ainda não abriu nenhum banco, mas outro processo poderia estar escrevendo.
//!
//! Marcadores e rotação:
//! - Só um conjunto completo recebe `MANIFEST.txt`. Conjunto com falha recebe `INCOMPLETO.txt` e
//!   nunca conta como válido.
//! - A rotação de conjuntos válidos só roda depois de o conjunto novo estar completo, reverifica
//!   esse conjunto antes de apagar qualquer coisa e só toca em pastas criadas por este módulo
//!   (nome com carimbo UTC e `MANIFEST.txt`).
//! - Para não acumular espaço com tentativas que falharam, só o conjunto incompleto mais recente
//!   é mantido (para diagnóstico); os incompletos anteriores, também criados por este módulo, são
//!   removidos.

use crate::storage::paths::{self, DatabaseFile};
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Quantidade de conjuntos de backup válidos mantidos pela rotação.
pub const KEEP_BACKUP_SETS: usize = 5;
const BACKUPS_DIR: &str = "backups";
const MANIFEST: &str = "MANIFEST.txt";
const INCOMPLETE: &str = "INCOMPLETO.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryStatus {
    Verified,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct BackupEntry {
    pub label: String,
    pub status: EntryStatus,
    /// Tamanho da cópia verificada (0 quando falhou).
    pub size_bytes: u64,
    /// Momento (UTC) em que ESTE banco foi copiado. Cada banco tem o seu.
    pub captured_utc: String,
}

#[derive(Clone, Debug, Default)]
pub struct BackupReport {
    /// Pasta do conjunto criado nesta execução (ausente quando nada foi copiado).
    pub directory: Option<PathBuf>,
    /// Não existia nenhum banco: nada a perder e nada foi criado em disco.
    pub nothing_to_back_up: bool,
    pub entries: Vec<BackupEntry>,
    pub rotated: Vec<String>,
    pub rotation_skipped: Option<String>,
    /// Conjuntos incompletos antigos removidos (só o mais recente é mantido).
    pub pruned: Vec<String>,
    /// Falha ao preparar o conjunto (por exemplo, não foi possível criar a pasta).
    pub error: Option<String>,
}

impl BackupReport {
    /// Todos os bancos foram copiados e verificados.
    pub fn is_complete(&self) -> bool {
        self.error.is_none()
            && self.directory.is_some()
            && !self.entries.is_empty()
            && self
                .entries
                .iter()
                .all(|entry| entry.status == EntryStatus::Verified)
    }

    /// Garantia usada por `storage::startup` para liberar migrações: ou não havia nada a perder,
    /// ou todo banco existente foi copiado e verificado. Backup com falha ou incompleto NUNCA é
    /// seguro para migrar.
    pub fn is_safe_to_migrate(&self) -> bool {
        self.nothing_to_back_up || self.is_complete()
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries.iter().map(|entry| entry.size_bytes).sum()
    }

    pub fn summary(&self) -> String {
        if self.nothing_to_back_up {
            return "Backup: nenhum banco SQLite encontrado; nada a copiar.".to_string();
        }
        if let Some(error) = &self.error {
            return format!("Backup: FALHOU ({error}). Os bancos originais não foram alterados.");
        }
        let verified = self
            .entries
            .iter()
            .filter(|entry| entry.status == EntryStatus::Verified)
            .count();
        let mut text = format!(
            "Backup: {verified}/{} bancos copiados e verificados ({})",
            self.entries.len(),
            format_bytes(self.total_bytes())
        );
        if let Some(directory) = &self.directory {
            text.push_str(&format!(" em {}", directory.display()));
        }
        text.push_str(
            "\n  - consistência por banco (instantâneo individual); o conjunto NÃO é um único \
             instante lógico",
        );
        for entry in &self.entries {
            if let EntryStatus::Failed(reason) = &entry.status {
                text.push_str(&format!("\n  - FALHA em {}: {reason}", entry.label));
            }
        }
        if !self.rotated.is_empty() {
            text.push_str(&format!(
                "\n  - rotação removeu {} conjunto(s) válido(s) antigo(s)",
                self.rotated.len()
            ));
        }
        if !self.pruned.is_empty() {
            text.push_str(&format!(
                "\n  - removeu {} conjunto(s) incompleto(s) antigo(s)",
                self.pruned.len()
            ));
        }
        if let Some(reason) = &self.rotation_skipped {
            text.push_str(&format!("\n  - rotação não executada: {reason}"));
        }
        text
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    }
}

pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// Carimbo UTC `AAAAMMDDTHHMMSSZ` (ordenável como texto) sem depender de crates de data.
fn utc_stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let remainder = secs % 86_400;
    let (hour, minute, second) = (remainder / 3600, (remainder % 3600) / 60, remainder % 60);
    // Conversão dias -> data civil (algoritmo de Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
}

/// Reconhece exatamente os nomes que este módulo cria: `AAAAMMDDTHHMMSSZ` ou `...Z-N`.
fn is_set_name(name: &str) -> bool {
    let (stamp, suffix) = match name.split_once('-') {
        Some((stamp, suffix)) => (stamp, Some(suffix)),
        None => (name, None),
    };
    let bytes = stamp.as_bytes();
    let stamp_ok = bytes.len() == 16
        && bytes[8] == b'T'
        && bytes[15] == b'Z'
        && bytes[..8].iter().all(u8::is_ascii_digit)
        && bytes[9..15].iter().all(u8::is_ascii_digit);
    let suffix_ok = suffix.map_or(true, |text| {
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
    });
    stamp_ok && suffix_ok
}

fn set_sort_key(name: &str) -> (String, u32) {
    match name.split_once('-') {
        Some((stamp, number)) => (stamp.to_string(), number.parse().unwrap_or(0)),
        None => (name.to_string(), 0),
    }
}

#[cfg(unix)]
fn restrict(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn restrict(_path: &Path, _mode: u32) {}

fn create_set_dir(root: &Path, now: u64) -> io::Result<(String, PathBuf)> {
    fs::create_dir_all(root)?;
    restrict(root, 0o700);
    let stamp = utc_stamp(now);
    for attempt in 0..1000u32 {
        let name = if attempt == 0 {
            stamp.clone()
        } else {
            format!("{stamp}-{attempt}")
        };
        let path = root.join(&name);
        match fs::create_dir(&path) {
            Ok(()) => {
                restrict(&path, 0o700);
                return Ok((name, path));
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "não foi possível escolher um nome livre para o backup",
    ))
}

fn schema_objects(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))
}

/// Copia um banco com `VACUUM INTO` abrindo o original só para leitura.
/// Devolve a quantidade de objetos de esquema do original, usada na verificação.
fn copy_one(source: &Path, destination: &Path) -> Result<i64, String> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("não foi possível criar a pasta do backup: {error}"))?;
    }
    let target = destination
        .to_str()
        .ok_or_else(|| "o caminho do backup não é UTF-8".to_string())?;
    let conn = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("não foi possível abrir o original (somente leitura): {error}"))?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    conn.execute("VACUUM INTO ?1", [target])
        .map_err(|error| format!("VACUUM INTO falhou: {error}"))?;
    schema_objects(&conn).map_err(|error| error.to_string())
}

fn verify_copy(destination: &Path, expected_objects: i64) -> Result<(), String> {
    let size = fs::metadata(destination)
        .map_err(|error| format!("o arquivo de backup não existe: {error}"))?
        .len();
    if size == 0 {
        return Err("o arquivo de backup está vazio".to_string());
    }
    let conn = Connection::open_with_flags(destination, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| format!("não foi possível reabrir o backup: {error}"))?;
    let verdict: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|error| format!("integrity_check falhou: {error}"))?;
    if verdict != "ok" {
        return Err(format!("integrity_check do backup: {verdict}"));
    }
    let objects = schema_objects(&conn).map_err(|error| error.to_string())?;
    if objects != expected_objects {
        return Err(format!(
            "o backup tem {objects} objetos de esquema; o original tinha {expected_objects}"
        ));
    }
    Ok(())
}

fn sets_where(root: &Path, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut names: Vec<String> = match fs::read_dir(root) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| is_set_name(name) && keep(name))
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort_by_key(|name| set_sort_key(name));
    names
}

/// Conjuntos completos (têm `MANIFEST.txt`), do mais antigo para o mais novo.
fn valid_sets(root: &Path) -> Vec<String> {
    sets_where(root, |name| root.join(name).join(MANIFEST).is_file())
}

/// Conjuntos de tentativas que falharam (têm `INCOMPLETO.txt` e não têm manifesto).
fn incomplete_sets(root: &Path) -> Vec<String> {
    sets_where(root, |name| {
        root.join(name).join(INCOMPLETE).is_file() && !root.join(name).join(MANIFEST).exists()
    })
}

fn rotate(
    root: &Path,
    keep: usize,
    current: &str,
    copies: &[(PathBuf, i64)],
    report: &mut BackupReport,
) {
    if keep == 0 {
        report.rotation_skipped = Some("retenção igual a zero: rotação desativada".to_string());
        return;
    }
    // Reverifica o conjunto novo imediatamente antes de apagar qualquer coisa antiga.
    for (path, objects) in copies {
        if let Err(reason) = verify_copy(path, *objects) {
            report.rotation_skipped = Some(format!(
                "o backup novo não passou na reverificação ({}): {reason}",
                path.display()
            ));
            return;
        }
    }
    let names = valid_sets(root);
    if !names.iter().any(|name| name == current) {
        report.rotation_skipped =
            Some("o conjunto novo não tem manifesto; nada foi apagado".to_string());
        return;
    }
    let excess = names.len().saturating_sub(keep);
    for name in names.iter().take(excess) {
        if name == current {
            continue;
        }
        match fs::remove_dir_all(root.join(name)) {
            Ok(()) => report.rotated.push(name.clone()),
            Err(error) => {
                report.rotation_skipped = Some(format!("falha ao remover {name}: {error}"));
                break;
            }
        }
    }
}

/// Mantém só o conjunto incompleto mais recente, para não acumular espaço com tentativas que
/// falharam. Só remove pastas que este módulo criou e marcou como incompletas.
fn prune_incomplete(root: &Path, report: &mut BackupReport) {
    let names = incomplete_sets(root);
    let excess = names.len().saturating_sub(1);
    for name in names.iter().take(excess) {
        if fs::remove_dir_all(root.join(name)).is_ok() {
            report.pruned.push(name.clone());
        }
    }
}

fn create_backup_set(
    inventory: &[DatabaseFile],
    root: &Path,
    keep: usize,
    now: u64,
) -> BackupReport {
    let mut report = BackupReport::default();
    if inventory.is_empty() {
        report.nothing_to_back_up = true;
        return report;
    }
    let (name, set_dir) = match create_set_dir(root, now) {
        Ok(created) => created,
        Err(error) => {
            report.error = Some(format!("não foi possível criar a pasta de backup: {error}"));
            return report;
        }
    };
    report.directory = Some(set_dir.clone());

    let mut copies: Vec<(PathBuf, i64)> = Vec::new();
    for database in inventory {
        let destination = set_dir.join(&database.label);
        let outcome = copy_one(&database.path, &destination).and_then(|objects| {
            verify_copy(&destination, objects)?;
            copies.push((destination.clone(), objects));
            Ok(())
        });
        let captured_utc = utc_stamp(now_secs());
        match outcome {
            Ok(()) => {
                restrict(&destination, 0o600);
                let size_bytes = fs::metadata(&destination).map(|m| m.len()).unwrap_or(0);
                report.entries.push(BackupEntry {
                    label: database.label.clone(),
                    status: EntryStatus::Verified,
                    size_bytes,
                    captured_utc,
                });
            }
            Err(reason) => report.entries.push(BackupEntry {
                label: database.label.clone(),
                status: EntryStatus::Failed(reason),
                size_bytes: 0,
                captured_utc,
            }),
        }
    }

    let listing: String = report
        .entries
        .iter()
        .map(|entry| match &entry.status {
            EntryStatus::Verified => format!(
                "{}\tverificado\t{} bytes\tcopiado_em={}\n",
                entry.label, entry.size_bytes, entry.captured_utc
            ),
            EntryStatus::Failed(reason) => format!(
                "{}\tFALHA: {reason}\ttentativa_em={}\n",
                entry.label, entry.captured_utc
            ),
        })
        .collect();
    let complete = report
        .entries
        .iter()
        .all(|entry| entry.status == EntryStatus::Verified);
    let marker = if complete { MANIFEST } else { INCOMPLETE };
    let body = format!(
        "grifo-backup v1\nconjunto={name}\n\
         aviso=Cada banco foi copiado como um instantâneo consistente (VACUUM INTO). \
         O conjunto NÃO representa um único instante lógico: os bancos foram copiados em \
         sequência e cada linha informa quando.\n{listing}"
    );
    if let Err(error) = fs::write(set_dir.join(marker), body) {
        report.error = Some(format!("não foi possível gravar {marker}: {error}"));
        return report;
    }

    if report.is_complete() {
        rotate(root, keep, &name, &copies, &mut report);
    } else {
        report.rotation_skipped =
            Some("o backup novo está incompleto; nenhum backup antigo foi apagado".to_string());
    }
    prune_incomplete(root, &mut report);
    report
}

/// Backup de TODOS os bancos conhecidos (dados e locais legados) imediatamente antes de uma
/// migração pendente. Chamado somente por `storage::startup`.
pub(crate) fn run_pre_migration_backup(data: &Path, legacy: &Path, now: u64) -> BackupReport {
    create_backup_set(
        &paths::inventory_for(data, legacy),
        &data.join(BACKUPS_DIR),
        KEEP_BACKUP_SETS,
        now,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::paths::TestDataDir;

    const NOON: u64 = 1_700_000_000; // 2023-11-14T22:13:20Z

    fn entry(label: &str, path: &Path) -> DatabaseFile {
        DatabaseFile {
            label: label.to_string(),
            path: path.to_path_buf(),
        }
    }

    fn make_db(path: &Path, rows: i64, wal: bool) -> Connection {
        let conn = Connection::open(path).unwrap();
        if wal {
            let _mode: String = conn
                .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
                .unwrap();
        }
        conn.execute_batch("CREATE TABLE t(x INTEGER)").unwrap();
        for index in 0..rows {
            conn.execute("INSERT INTO t(x) VALUES (?1)", [index])
                .unwrap();
        }
        conn
    }

    fn count_rows(path: &Path) -> i64 {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        conn.query_row("SELECT count(*) FROM t", [], |row| row.get(0))
            .unwrap()
    }

    fn fake_valid_set(root: &Path, secs: u64) -> String {
        let name = utc_stamp(secs);
        let dir = root.join(&name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(MANIFEST), "grifo-backup v1\n").unwrap();
        name
    }

    fn fake_incomplete_set(root: &Path, secs: u64) -> String {
        let name = utc_stamp(secs);
        let dir = root.join(&name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(INCOMPLETE), "falhou\n").unwrap();
        name
    }

    #[test]
    fn utc_stamp_matches_known_instants() {
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        assert_eq!(utc_stamp(NOON), "20231114T221320Z");
        assert_eq!(utc_stamp(951_782_400), "20000229T000000Z");
        assert_eq!(utc_stamp(1_709_164_800), "20240229T000000Z");
    }

    #[test]
    fn set_names_are_recognised_strictly() {
        for good in [
            "20231114T221320Z",
            "20231114T221320Z-1",
            "20231114T221320Z-12",
        ] {
            assert!(is_set_name(good), "{good}");
        }
        for bad in [
            "notes",
            "20231114T221320",
            "20231114T221320Z-",
            "20231114T221320Z-x",
            "2023111T2213200Z",
            "backups",
        ] {
            assert!(!is_set_name(bad), "{bad}");
        }
    }

    #[test]
    fn same_second_suffix_sorts_numerically() {
        let mut names = vec![
            "20231114T221320Z-10".to_string(),
            "20231114T221320Z-2".to_string(),
            "20231114T221320Z".to_string(),
        ];
        names.sort_by_key(|name| set_sort_key(name));
        assert_eq!(
            names,
            vec![
                "20231114T221320Z",
                "20231114T221320Z-2",
                "20231114T221320Z-10"
            ]
        );
    }

    #[test]
    fn backup_is_verified_and_original_bytes_are_untouched() {
        let scratch = TestDataDir::new("backup-ok");
        let source = scratch.path().join("main.db");
        drop(make_db(&source, 50, false));
        let before = fs::read(&source).unwrap();
        let root = scratch.path().join("backups");

        let report = create_backup_set(&[entry("main.db", &source)], &root, 5, NOON);

        assert!(report.is_complete(), "{}", report.summary());
        assert!(report.is_safe_to_migrate());
        let set = root.join("20231114T221320Z");
        assert_eq!(report.directory.as_deref(), Some(set.as_path()));
        assert!(set.join(MANIFEST).is_file());
        assert_eq!(count_rows(&set.join("main.db")), 50);
        assert!(report.total_bytes() > 0);
        assert_eq!(
            fs::read(&source).unwrap(),
            before,
            "o original foi alterado"
        );
    }

    #[test]
    fn manifest_and_summary_state_the_consistency_limits() {
        let scratch = TestDataDir::new("backup-limits");
        let source = scratch.path().join("main.db");
        drop(make_db(&source, 3, false));
        let root = scratch.path().join("backups");

        let report = create_backup_set(&[entry("main.db", &source)], &root, 5, NOON);

        let manifest = fs::read_to_string(root.join("20231114T221320Z").join(MANIFEST)).unwrap();
        assert!(manifest.contains("NÃO representa um único instante lógico"));
        assert!(manifest.contains("main.db\tverificado\t"));
        assert!(manifest.contains("copiado_em="));
        assert!(report.summary().contains("NÃO é um único instante lógico"));
        assert!(!report.summary().to_lowercase().contains("atômic"));
    }

    #[test]
    fn rows_still_in_the_wal_are_included() {
        let scratch = TestDataDir::new("backup-wal");
        let source = scratch.path().join("wal.db");
        let _writer = make_db(&source, 40, true); // conexão aberta: dados podem estar só no -wal
        let before = fs::read(&source).unwrap();
        let root = scratch.path().join("backups");

        let report = create_backup_set(&[entry("wal.db", &source)], &root, 5, NOON);

        assert!(report.is_complete(), "{}", report.summary());
        assert_eq!(
            count_rows(&root.join("20231114T221320Z").join("wal.db")),
            40
        );
        assert_eq!(
            fs::read(&source).unwrap(),
            before,
            "o original foi alterado"
        );
    }

    #[test]
    fn corrupt_source_marks_set_incomplete_and_never_rotates() {
        let scratch = TestDataDir::new("backup-corrupt");
        let root = scratch.path().join("backups");
        let old: Vec<String> = (0..6)
            .map(|i| fake_valid_set(&root, 1_600_000_000 + i * 86_400))
            .collect();
        let bad = scratch.path().join("bad.db");
        fs::write(&bad, b"isto nao e um banco sqlite ".repeat(200)).unwrap();
        let good = scratch.path().join("good.db");
        drop(make_db(&good, 3, false));

        let report = create_backup_set(
            &[entry("good.db", &good), entry("bad.db", &bad)],
            &root,
            2,
            NOON,
        );

        assert!(!report.is_complete());
        assert!(!report.is_safe_to_migrate());
        assert!(report.rotated.is_empty());
        assert!(report.rotation_skipped.is_some());
        let set = root.join("20231114T221320Z");
        assert!(set.join(INCOMPLETE).is_file());
        assert!(!set.join(MANIFEST).exists());
        for name in old {
            assert!(root.join(name).is_dir(), "backup antigo foi apagado");
        }
    }

    #[test]
    fn missing_source_is_reported_as_failure() {
        let scratch = TestDataDir::new("backup-missing");
        let root = scratch.path().join("backups");
        let ghost = scratch.path().join("ghost.db");
        let report = create_backup_set(&[entry("ghost.db", &ghost)], &root, 5, NOON);
        assert!(!report.is_complete());
        assert!(!report.is_safe_to_migrate());
        assert!(matches!(report.entries[0].status, EntryStatus::Failed(_)));
    }

    #[test]
    fn rotation_keeps_newest_and_ignores_foreign_directories() {
        let scratch = TestDataDir::new("backup-rotate");
        let root = scratch.path().join("backups");
        for i in 0..4 {
            fake_valid_set(&root, 1_600_000_000 + i * 86_400);
        }
        fs::create_dir_all(root.join("notas")).unwrap();
        fs::write(root.join("notas").join("minha.txt"), "nao mexa").unwrap();
        let source = scratch.path().join("main.db");
        drop(make_db(&source, 5, false));

        let report = create_backup_set(&[entry("main.db", &source)], &root, 3, NOON);

        assert!(report.is_complete(), "{}", report.summary());
        assert_eq!(report.rotated.len(), 2, "{}", report.summary());
        assert_eq!(valid_sets(&root).len(), 3);
        assert!(valid_sets(&root).contains(&utc_stamp(NOON)));
        assert!(root.join("notas").join("minha.txt").is_file());
    }

    #[test]
    fn only_the_newest_incomplete_set_is_kept() {
        let scratch = TestDataDir::new("backup-prune");
        let root = scratch.path().join("backups");
        let valid = fake_valid_set(&root, 1_600_000_000);
        let oldest = fake_incomplete_set(&root, 1_500_000_000);
        let middle = fake_incomplete_set(&root, 1_510_000_000);
        let newest = fake_incomplete_set(&root, 1_520_000_000);
        fs::create_dir_all(root.join("notas")).unwrap();
        let source = scratch.path().join("main.db");
        drop(make_db(&source, 5, false));

        let report = create_backup_set(&[entry("main.db", &source)], &root, 5, NOON);

        assert!(report.is_complete(), "{}", report.summary());
        assert_eq!(report.pruned.len(), 2, "{}", report.summary());
        assert!(!root.join(&oldest).exists());
        assert!(!root.join(&middle).exists());
        assert!(
            root.join(&newest).is_dir(),
            "o incompleto mais recente deve ficar"
        );
        assert!(
            root.join(&valid).is_dir(),
            "backup válido não pode ser tocado"
        );
        assert!(root.join("notas").is_dir());
    }

    #[test]
    fn nothing_to_back_up_creates_nothing_on_disk() {
        let scratch = TestDataDir::new("backup-empty");
        let root = scratch.path().join("backups");
        let report = create_backup_set(&[], &root, 5, NOON);
        assert!(report.nothing_to_back_up);
        assert!(report.is_safe_to_migrate());
        assert!(!report.is_complete());
        assert!(!root.exists());
    }

    #[test]
    fn two_backups_in_the_same_second_get_distinct_folders() {
        let scratch = TestDataDir::new("backup-same-second");
        let root = scratch.path().join("backups");
        let source = scratch.path().join("main.db");
        drop(make_db(&source, 2, false));
        let inventory = [entry("main.db", &source)];

        let first = create_backup_set(&inventory, &root, 5, NOON);
        let second = create_backup_set(&inventory, &root, 5, NOON);

        assert!(first.is_complete() && second.is_complete());
        assert_ne!(first.directory, second.directory);
        assert!(root.join("20231114T221320Z-1").is_dir());
    }
}
