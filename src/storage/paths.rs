//! Caminhos centralizados para dados locais do usuário.
use std::io;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    PathBuf::from("GrifoAgente")
}

pub fn data_file(name: &str) -> PathBuf {
    data_dir().join(name)
}

fn migrate_file(old: &str, new: PathBuf) -> io::Result<()> {
    let source = PathBuf::from(old);
    if !source.exists() || new.exists() {
        return Ok(());
    }
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(source, new)
}

fn migrate_tree_directory() -> io::Result<()> {
    let old = PathBuf::from("trees");
    let new = data_dir().join("trees");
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

/// Cria o diretório privado de dados e migra arquivos da versão antiga sem sobrescrever dados.
pub fn prepare() -> io::Result<()> {
    std::fs::create_dir_all(data_dir())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(data_dir(), std::fs::Permissions::from_mode(0o700))?;
    }
    for name in [
        "grifo.sqlite3",
        "grifo.sqlite3-wal",
        "grifo.sqlite3-shm",
        "grifo-config.json",
        "grifo-secrets.json",
        "grifo-secrets.json.tmp",
    ] {
        migrate_file(name, data_file(name))?;
    }
    migrate_tree_directory()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["grifo-config.json", "grifo-secrets.json"] {
            let path = data_file(name);
            if path.is_file() {
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            }
        }
    }
    Ok(())
}
