//! Caminhos centralizados para dados locais do usuário.
use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// Variável de ambiente que redefine o diretório de dados (testes e instalações personalizadas).
/// Vazia ou ausente: vale `GrifoAgente/Database`, relativo ao diretório atual.
pub const DATA_DIR_ENV: &str = "GRIFO_DATA_DIR";
const DEFAULT_DATA_DIR: &str = "GrifoAgente/Database";

/// Banco principal: histórico, índices lógicos, tarefas de trabalho, Sentinela, Git e símbolos.
pub const DB_MAIN: &str = "grifo.sqlite3";
/// Catálogo de projetos do gerenciador de workspace.
pub const DB_PROJECTS: &str = "projects.sqlite3";
/// Fila persistente do agendador.
pub const DB_TASKS: &str = "tasks.sqlite3";
/// Índice técnico reconstruível de símbolos e chamadas.
pub const DB_SYMBOLS: &str = "symbols.sqlite3";
/// Subpasta com um banco `.sqlite` por subprojeto da árvore.
pub const TREES_SUBDIR: &str = "trees";
pub const TREE_EXTENSION: &str = "sqlite";

fn resolve_data_dir(value: Option<OsString>) -> PathBuf {
    match value {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(DEFAULT_DATA_DIR),
    }
}

#[cfg(test)]
thread_local! {
    static TEST_DATA_DIR: std::cell::RefCell<Option<PathBuf>> = std::cell::RefCell::new(None);
}

#[cfg(test)]
fn test_override() -> Option<PathBuf> {
    TEST_DATA_DIR.with(|cell| cell.borrow().clone())
}

#[cfg(not(test))]
fn test_override() -> Option<PathBuf> {
    None
}

/// Diretório privado dos bancos ativos. Ordem: redirecionamento de teste (somente `cfg(test)`),
/// `GRIFO_DATA_DIR`, e por fim `GrifoAgente/Database`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = test_override() {
        return dir;
    }
    resolve_data_dir(std::env::var_os(DATA_DIR_ENV))
}

pub fn data_file(name: &str) -> PathBuf {
    data_dir().join(name)
}

/// Diretório legado usado antes da separação entre dados ativos e histórico.
/// Com GRIFO_DATA_DIR personalizado, mantém a compatibilidade antiga com arquivos na pasta atual.
pub fn legacy_data_dir() -> PathBuf {
    if test_override().is_some() || std::env::var_os(DATA_DIR_ENV).is_some() {
        PathBuf::from(".")
    } else {
        PathBuf::from("GrifoAgente")
    }
}

/// Pasta dos bancos de árvore (um `.sqlite` por subprojeto).
pub fn trees_dir() -> PathBuf {
    data_dir().join(TREES_SUBDIR)
}

/// Um banco SQLite conhecido do Grifo e o rótulo estável usado dentro dos backups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatabaseFile {
    pub label: String,
    pub path: PathBuf,
}

fn tree_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .map_or(false, |extension| extension == TREE_EXTENSION)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    files.sort();
    files
}

/// Inventário dos bancos SQLite que existem hoje. Só lista; não abre, não move, não altera.
/// `data` é o diretório de dados; `legacy` é a pasta onde versões antigas gravavam
/// (relativa ao diretório atual). Entradas legadas recebem o prefixo `legacy-root/` e são
/// omitidas quando apontam para o mesmo arquivo de um banco já listado.
pub fn inventory_for(data: &Path, legacy: &Path) -> Vec<DatabaseFile> {
    let mut found = Vec::new();
    for name in [DB_MAIN, DB_PROJECTS, DB_TASKS, DB_SYMBOLS] {
        let path = data.join(name);
        if path.is_file() {
            found.push(DatabaseFile {
                label: name.to_string(),
                path,
            });
        }
    }
    for path in tree_files(&data.join(TREES_SUBDIR)) {
        let Some(file) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        found.push(DatabaseFile {
            label: format!("{TREES_SUBDIR}/{file}"),
            path,
        });
    }

    let known: HashSet<PathBuf> = found
        .iter()
        .filter_map(|database| database.path.canonicalize().ok())
        .collect();
    let mut legacy_found = Vec::new();
    for name in [DB_MAIN, DB_PROJECTS, DB_TASKS] {
        let old = legacy.join(name);
        if old.is_file() {
            legacy_found.push(DatabaseFile {
                label: format!("legacy-root/{name}"),
                path: old,
            });
        }
    }
    for path in tree_files(&legacy.join(TREES_SUBDIR)) {
        let Some(file) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        legacy_found.push(DatabaseFile {
            label: format!("legacy-root/{TREES_SUBDIR}/{file}"),
            path,
        });
    }
    for entry in legacy_found {
        let duplicate = entry
            .path
            .canonicalize()
            .ok()
            .map_or(false, |path| known.contains(&path));
        if !duplicate {
            found.push(entry);
        }
    }
    found
}

/// Inventário do diretório de dados atual mais os locais legados relativos ao diretório atual.
pub fn sqlite_inventory() -> Vec<DatabaseFile> {
    inventory_for(&data_dir(), &legacy_data_dir())
}

/// Redireciona `data_dir()` para uma pasta temporária **somente na thread do teste** e a remove
/// ao sair de escopo. Não altera variáveis de ambiente, então não interfere em testes paralelos.
/// Limite: código que roda em outra thread (`spawn_blocking`, runtime multi-thread) não
/// enxerga o redirecionamento.
#[cfg(test)]
pub struct TestDataDir {
    path: PathBuf,
}

#[cfg(test)]
impl TestDataDir {
    pub fn new(label: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = format!(
            "grifo-test-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(unique);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("cria o diretório de dados de teste");
        TEST_DATA_DIR.with(|cell| *cell.borrow_mut() = Some(path.clone()));
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
impl Drop for TestDataDir {
    fn drop(&mut self) {
        TEST_DATA_DIR.with(|cell| *cell.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Arquivos soltos da versão antiga (relativos ao diretório atual) que viram arquivos do
/// diretório de dados.
const LEGACY_FILES: [&str; 3] = [
    "grifo-config.json",
    "grifo-secrets.json",
    "grifo-secrets.json.tmp",
];

fn migrate_file(old: &Path, new: PathBuf) -> io::Result<()> {
    let source = old.to_path_buf();
    if !source.exists() || new.exists() {
        return Ok(());
    }
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(source, new)
}

fn migrate_sqlite_bundle(data: &Path, legacy: &Path, name: &str) -> io::Result<()> {
    let source = legacy.join(name);
    let destination = data.join(name);
    if destination.exists() || !source.exists() {
        return Ok(());
    }

    let sidecars = [format!("{name}-wal"), format!("{name}-shm")];
    for sidecar in &sidecars {
        if data.join(sidecar).exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!(
                    "Existe um arquivo SQLite auxiliar sem banco correspondente: {}",
                    data.join(sidecar).display()
                ),
            ));
        }
    }

    let mut moved = Vec::new();
    for sidecar in &sidecars {
        let old = legacy.join(sidecar);
        if old.exists() {
            let new = data.join(sidecar);
            std::fs::rename(&old, &new)?;
            moved.push((new, old));
        }
    }

    if let Err(error) = std::fs::rename(&source, &destination) {
        for (new, old) in moved.into_iter().rev() {
            let _ = std::fs::rename(new, old);
        }
        return Err(error);
    }
    Ok(())
}

fn migrate_tree_directory(data: &Path, legacy: &Path) -> io::Result<()> {
    let old = legacy.join(TREES_SUBDIR);
    let new = data.join(TREES_SUBDIR);
    if !old.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(&new)?;
    for entry in std::fs::read_dir(&old)? {
        let entry = entry?;
        let target = new.join(entry.file_name());
        if !target.exists() {
            std::fs::rename(entry.path(), target)?;
        }
    }
    if std::fs::read_dir(&old)?.next().is_none() {
        std::fs::remove_dir(old)?;
    }
    Ok(())
}

/// Migrações da versão antiga que `prepare_in(.., true)` executaria agora. Só lista; não move
/// nada. Usa exatamente as mesmas condições das migrações: origem existe e destino não existe.
pub fn pending_migrations(data: &Path, legacy: &Path) -> Vec<String> {
    let mut pending = Vec::new();
    for name in [DB_MAIN, DB_PROJECTS, DB_TASKS] {
        if legacy.join(name).exists() && !data.join(name).exists() {
            pending.push(format!(
                "{name}: {} -> {}",
                legacy.join(name).display(),
                data.join(name).display()
            ));
        }
    }
    for name in LEGACY_FILES {
        if legacy.join(name).exists() && !data.join(name).exists() {
            pending.push(format!(
                "{name}: {} -> {}",
                legacy.join(name).display(),
                data.join(name).display()
            ));
        }
    }
    let old_trees = legacy.join(TREES_SUBDIR);
    if let Ok(entries) = std::fs::read_dir(&old_trees) {
        let new_trees = data.join(TREES_SUBDIR);
        if entries
            .flatten()
            .any(|entry| !new_trees.join(entry.file_name()).exists())
        {
            pending.push(format!(
                "{TREES_SUBDIR}/: {} -> {}",
                old_trees.display(),
                new_trees.display()
            ));
        }
    }
    pending
}

/// Cria o diretório privado de dados e, SOMENTE se `allow_migrations`, migra arquivos da versão
/// antiga sem sobrescrever dados. `allow_migrations` deve vir de uma decisão baseada em backup
/// verificado (`storage::startup`); por isso esta função não é pública fora de `storage`.
pub(super) fn prepare_in(data: &Path, legacy: &Path, allow_migrations: bool) -> io::Result<()> {
    std::fs::create_dir_all(data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(data, std::fs::Permissions::from_mode(0o700))?;
    }
    if allow_migrations {
        for name in [DB_MAIN, DB_PROJECTS, DB_TASKS] {
            migrate_sqlite_bundle(data, legacy, name)?;
        }
        for name in LEGACY_FILES {
            migrate_file(&legacy.join(name), data.join(name))?;
        }
        migrate_tree_directory(data, legacy)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["grifo-config.json", "grifo-secrets.json"] {
            let path = data.join(name);
            if path.is_file() {
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    #[test]
    fn default_data_dir_is_preserved() {
        assert_eq!(resolve_data_dir(None), PathBuf::from("GrifoAgente/Database"));
        assert_eq!(
            resolve_data_dir(Some(OsString::new())),
            PathBuf::from("GrifoAgente/Database")
        );
    }

    #[test]
    fn environment_variable_overrides_data_dir() {
        assert_eq!(
            resolve_data_dir(Some(OsString::from("/tmp/grifo-custom"))),
            PathBuf::from("/tmp/grifo-custom")
        );
    }

    #[test]
    fn test_guard_redirects_and_restores_data_dir() {
        let before = data_dir();
        {
            let guard = TestDataDir::new("paths");
            assert_eq!(data_dir(), guard.path());
            assert_eq!(data_file("x"), guard.path().join("x"));
            assert_eq!(trees_dir(), guard.path().join("trees"));
        }
        assert_eq!(data_dir(), before);
    }

    #[test]
    fn inventory_lists_only_existing_sqlite_files_with_stable_labels() {
        let root = TestDataDir::new("inventory");
        let data = root.path().join("data");
        let legacy = root.path().join("legacy");
        touch(&data.join(DB_MAIN));
        touch(&data.join(DB_TASKS));
        touch(&data.join("trees").join("a.sqlite"));
        touch(&data.join("trees").join("notas.txt"));
        touch(&legacy.join(DB_MAIN));
        touch(&legacy.join("trees").join("antiga.sqlite"));

        let labels: Vec<String> = inventory_for(&data, &legacy)
            .into_iter()
            .map(|database| database.label)
            .collect();
        assert_eq!(
            labels,
            vec![
                "grifo.sqlite3",
                "tasks.sqlite3",
                "trees/a.sqlite",
                "legacy-root/grifo.sqlite3",
                "legacy-root/trees/antiga.sqlite",
            ]
        );
    }

    #[test]
    fn inventory_does_not_list_the_same_file_twice() {
        let root = TestDataDir::new("inventory-dup");
        let data = root.path().join("data");
        touch(&data.join(DB_MAIN));
        touch(&data.join("trees").join("a.sqlite"));
        let labels: Vec<String> = inventory_for(&data, &data)
            .into_iter()
            .map(|database| database.label)
            .collect();
        assert_eq!(labels, vec!["grifo.sqlite3", "trees/a.sqlite"]);
    }

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().map_or(false, |e| e == "rs") {
                out.push(path);
            }
        }
    }

    /// Guarda contra um novo banco SQLite nascer fora do inventário (e, portanto, fora do backup).
    #[test]
    fn every_sqlite_name_in_the_sources_is_inventoried() {
        let known = [DB_MAIN, DB_PROJECTS, DB_TASKS, "{}.sqlite"];
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let this_file = src.join("storage").join("paths.rs");
        let mut files = Vec::new();
        rust_files(&src, &mut files);

        let mut unknown = Vec::new();
        for file in files.into_iter().filter(|f| f != &this_file) {
            let text = std::fs::read_to_string(&file).unwrap();
            for suffix in [".sqlite3\"", ".sqlite\""] {
                for (index, _) in text.match_indices(suffix) {
                    let start = text[..index].rfind('"').map_or(0, |i| i + 1);
                    let literal = &text[start..index + suffix.len() - 1];
                    if !known.contains(&literal) {
                        unknown.push(format!("{}: {literal}", file.display()));
                    }
                }
            }
        }
        assert!(
            unknown.is_empty(),
            "Banco SQLite fora do inventário de storage::paths (adicione-o lá e ao backup): {unknown:?}"
        );
    }

    fn legacy_layout(root: &Path) -> (PathBuf, PathBuf) {
        let data = root.join("data");
        let legacy = root.join("legacy");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join(DB_MAIN), b"banco-antigo").unwrap();
        std::fs::write(legacy.join("grifo-config.json"), b"config-antiga").unwrap();
        std::fs::create_dir_all(legacy.join("trees")).unwrap();
        std::fs::write(legacy.join("trees").join("a.sqlite"), b"arvore-antiga").unwrap();
        (data, legacy)
    }

    #[test]
    fn pending_migrations_lists_only_actionable_moves() {
        let root = TestDataDir::new("pending");
        let data = root.path().join("data");
        let legacy = root.path().join("legacy");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();
        assert!(pending_migrations(&data, &legacy).is_empty());

        touch(&legacy.join(DB_MAIN));
        touch(&legacy.join("grifo-config.json"));
        touch(&legacy.join("trees").join("a.sqlite"));
        assert_eq!(pending_migrations(&data, &legacy).len(), 3);

        // Destino já existe: não há migração pendente (o código antigo também não moveria).
        touch(&data.join(DB_MAIN));
        touch(&data.join("grifo-config.json"));
        touch(&data.join("trees").join("a.sqlite"));
        assert!(pending_migrations(&data, &legacy).is_empty());
    }

    #[test]
    fn prepare_in_without_permission_moves_nothing() {
        let root = TestDataDir::new("prepare-blocked");
        let (data, legacy) = legacy_layout(root.path());

        prepare_in(&data, &legacy, false).unwrap();

        assert!(data.is_dir());
        assert_eq!(std::fs::read(legacy.join(DB_MAIN)).unwrap(), b"banco-antigo");
        assert_eq!(
            std::fs::read(legacy.join("grifo-config.json")).unwrap(),
            b"config-antiga"
        );
        assert!(legacy.join("trees").join("a.sqlite").is_file());
        assert!(!data.join(DB_MAIN).exists());
        assert!(!data.join("grifo-config.json").exists());
        assert!(!data.join("trees").exists());
    }

    #[test]
    fn prepare_in_with_permission_keeps_the_previous_migration_behaviour() {
        let root = TestDataDir::new("prepare-allowed");
        let (data, legacy) = legacy_layout(root.path());

        prepare_in(&data, &legacy, true).unwrap();

        assert_eq!(std::fs::read(data.join(DB_MAIN)).unwrap(), b"banco-antigo");
        assert!(!legacy.join(DB_MAIN).exists());
        assert_eq!(
            std::fs::read(data.join("grifo-config.json")).unwrap(),
            b"config-antiga"
        );
        assert_eq!(
            std::fs::read(data.join("trees").join("a.sqlite")).unwrap(),
            b"arvore-antiga"
        );
    }

    #[test]
    fn prepare_in_migrates_all_known_sqlite_bundles() {
        let root = TestDataDir::new("all-db-migration");
        let data = root.path().join("data");
        let legacy = root.path().join("legacy");
        for name in [DB_MAIN, DB_PROJECTS, DB_TASKS] {
            touch(&legacy.join(name));
        }

        prepare_in(&data, &legacy, true).unwrap();

        for name in [DB_MAIN, DB_PROJECTS, DB_TASKS] {
            assert!(data.join(name).is_file(), "{name} deveria ser migrado");
            assert!(!legacy.join(name).exists(), "{name} antigo deveria ter sido movido");
        }
    }

    #[test]
    fn prepare_in_never_overwrites_an_existing_destination() {
        let root = TestDataDir::new("prepare-no-overwrite");
        let (data, legacy) = legacy_layout(root.path());
        std::fs::write(data.join(DB_MAIN), b"banco-novo").unwrap();

        prepare_in(&data, &legacy, true).unwrap();

        assert_eq!(std::fs::read(data.join(DB_MAIN)).unwrap(), b"banco-novo");
        assert_eq!(std::fs::read(legacy.join(DB_MAIN)).unwrap(), b"banco-antigo");
    }
}
