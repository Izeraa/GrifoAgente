//! Caminhos centralizados para dados locais do usuário.
use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// Variável de ambiente que redefine o diretório de dados (testes e instalações personalizadas).
/// Vazia ou ausente: vale `Database`, relativo ao diretório atual (a raiz do repositório quando o
/// Grifo é iniciado por `run.sh`). `GRIFO_DATA_DIR=GrifoAgente/Database` restaura o padrão anterior.
pub const DATA_DIR_ENV: &str = "GRIFO_DATA_DIR";
const DEFAULT_DATA_DIR: &str = "Database";

/// Banco central legado: ainda contém domínios que serão separados incrementalmente.
pub const DB_MAIN: &str = "grifo.sqlite3";
/// Histórico operacional de conversas.
pub const DB_MEMORY: &str = "memory.sqlite3";
/// Catálogo de projetos do gerenciador de workspace.
pub const DB_PROJECTS: &str = "projects.sqlite3";
/// Fila persistente do agendador.
pub const DB_TASKS: &str = "tasks.sqlite3";
/// Índice técnico reconstruível de símbolos e chamadas.
pub const DB_SYMBOLS: &str = "symbols.sqlite3";
/// Histórico Git indexado por repositório.
pub const DB_GIT: &str = "git.sqlite3";
/// Configurações de conexões com provedores de IA.
pub const DB_PROVIDERS: &str = "providers.sqlite3";
/// Catálogo de índices lógicos e relações §.
pub const DB_LOGICAL_INDICES: &str = "logical_indices.sqlite3";
/// Tarefas solicitadas pelo usuário, estados e handoffs.
pub const DB_WORK_TASKS: &str = "work_tasks.sqlite3";
/// Missões observadas, eventos, artefatos e propostas da Sentinela.
pub const DB_SENTINEL: &str = "sentinel.sqlite3";
/// Modo Colmeia: células de trabalho, redes, conexões e o registro do que circulou entre elas.
pub const DB_COLMEIA: &str = "colmeia.sqlite3";
/// Subpasta com um banco `.sqlite` por subprojeto da árvore.
pub const TREES_SUBDIR: &str = "trees";
pub const TREE_EXTENSION: &str = "sqlite";
/// Subpasta com uma loja de blocos (Modo LEGO) por arquivo trabalhado.
pub const LEGO_SUBDIR: &str = "lego";

fn resolve_data_dir(value: Option<OsString>) -> PathBuf {
    match value {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(DEFAULT_DATA_DIR),
    }
}

#[cfg(test)]
thread_local! {
    static TEST_DATA_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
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
/// `GRIFO_DATA_DIR`, e por fim `Database`.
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

/// Pasta das lojas do Modo LEGO (um `.sqlite` por arquivo).
pub fn lego_dir() -> PathBuf {
    data_dir().join(LEGO_SUBDIR)
}

/// Caminho do banco de uma loja LEGO (`Database/lego/<nome>.sqlite`). O nome já deve ter sido
/// validado por quem chama.
pub fn lego_store_path(name: &str) -> PathBuf {
    lego_dir().join(format!("{name}.{TREE_EXTENSION}"))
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
                        .is_some_and(|extension| extension == TREE_EXTENSION)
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
    for name in [
        DB_MEMORY,
        DB_PROJECTS,
        DB_TASKS,
        DB_SYMBOLS,
        DB_GIT,
        DB_PROVIDERS,
        DB_LOGICAL_INDICES,
        DB_WORK_TASKS,
        DB_SENTINEL,
        DB_COLMEIA,
    ] {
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

    for path in tree_files(&data.join(LEGO_SUBDIR)) {
        let Some(file) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        found.push(DatabaseFile {
            label: format!("{LEGO_SUBDIR}/{file}"),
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
            .is_some_and(|path| known.contains(&path));
        if !duplicate {
            found.push(entry);
        }
    }
    found
}

/// Inventário exclusivo dos bancos ativos em Database/. Bancos legados fora desse diretório
/// são reportados pelo startup, mas nunca são abertos pela Database Intelligence.
pub fn sqlite_inventory() -> Vec<DatabaseFile> {
    let active = data_dir();
    inventory_for(&active, &active)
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

/// Detecta arquivos legados que continuam no local original. Só lista; não move, copia ou abre nada.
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
    if data.join(DB_MAIN).is_file() {
        pending.push(format!("{DB_MAIN}: legado inativo preservado em Database/"));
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

/// Prepara somente o diretório novo. Nunca move, abre ou altera bancos legados.
pub(super) fn prepare_in(data: &Path) -> io::Result<()> {
    std::fs::create_dir_all(data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(data, std::fs::Permissions::from_mode(0o700))?;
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
        assert_eq!(resolve_data_dir(None), PathBuf::from("Database"));
        assert_eq!(
            resolve_data_dir(Some(OsString::new())),
            PathBuf::from("Database")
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
        touch(&data.join(DB_MEMORY));
        touch(&data.join(DB_TASKS));
        touch(&data.join(DB_SYMBOLS));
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
                "memory.sqlite3",
                "tasks.sqlite3",
                "symbols.sqlite3",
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
        touch(&data.join(DB_MEMORY));
        touch(&data.join("trees").join("a.sqlite"));
        let labels: Vec<String> = inventory_for(&data, &data)
            .into_iter()
            .map(|database| database.label)
            .collect();
        assert_eq!(labels, vec!["memory.sqlite3", "trees/a.sqlite"]);
    }

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    /// Guarda contra um novo banco SQLite nascer fora do inventário (e, portanto, fora do backup).
    #[test]
    fn every_sqlite_name_in_the_sources_is_inventoried() {
        let known = [
            DB_MAIN,
            DB_MEMORY,
            DB_PROJECTS,
            DB_TASKS,
            DB_SYMBOLS,
            DB_GIT,
            DB_PROVIDERS,
            DB_LOGICAL_INDICES,
            DB_WORK_TASKS,
            DB_SENTINEL,
            DB_COLMEIA,
            "{}.sqlite",
        ];
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let this_file = src.join("storage").join("paths.rs");
        let mut files = Vec::new();
        rust_files(&src, &mut files);

        let mut unknown = Vec::new();
        for file in files.into_iter().filter(|f| {
            f != &this_file
                && !f.ends_with("storage/catalog.rs")
                && !f.ends_with("storage/startup.rs")
        }) {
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

    #[test]
    fn lego_stores_are_inventoried_for_backup() {
        let root = std::env::temp_dir().join(format!("grifo-lego-inv-{}", std::process::id()));
        let data = root.join("data");
        let legacy = root.join("legacy");
        std::fs::create_dir_all(data.join(LEGO_SUBDIR)).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(data.join(LEGO_SUBDIR).join("projeto.sqlite"), b"x").unwrap();
        std::fs::write(data.join(LEGO_SUBDIR).join("ignorar.txt"), b"x").unwrap();
        let labels: Vec<String> = inventory_for(&data, &legacy)
            .into_iter()
            .map(|d| d.label)
            .collect();
        assert_eq!(labels, ["lego/projeto.sqlite"]);
        std::fs::remove_dir_all(&root).unwrap();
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
        let preserved = pending_migrations(&data, &legacy);
        assert_eq!(preserved.len(), 1);
        assert!(preserved[0].contains("legado inativo preservado"));
    }

    #[test]
    fn prepare_in_only_creates_new_directory_and_preserves_all_legacy_files() {
        let root = TestDataDir::new("prepare-preserve-legacy");
        let (data, legacy) = legacy_layout(root.path());

        prepare_in(&data).unwrap();

        assert!(data.is_dir());
        assert_eq!(
            std::fs::read(legacy.join(DB_MAIN)).unwrap(),
            b"banco-antigo"
        );
        assert_eq!(
            std::fs::read(legacy.join("grifo-config.json")).unwrap(),
            b"config-antiga"
        );
        assert_eq!(
            std::fs::read(legacy.join("trees").join("a.sqlite")).unwrap(),
            b"arvore-antiga"
        );
        assert!(!data.join(DB_MAIN).exists());
        assert!(!data.join("grifo-config.json").exists());
        assert!(!data.join("trees").exists());
    }
}
