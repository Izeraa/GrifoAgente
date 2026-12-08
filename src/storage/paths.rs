//! Caminhos centralizados para dados locais do usuário.
use std::io;
use std::path::PathBuf;

/// Nome do banco SQLite compartilhado pelos módulos do agente.
pub const DB_MAIN: &str = "grifo.sqlite3";

/// Diretório de dados: permite isolamento por instalação/teste via GRIFO_DATA_DIR.
/// Valor ausente ou vazio mantém o diretório legado padrão.
pub fn data_dir() -> PathBuf {
    match std::env::var_os("GRIFO_DATA_DIR") {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => PathBuf::from("GrifoAgente"),
    }
}

/// Diretório único das árvores SQLite.
pub fn trees_dir() -> PathBuf {
    data_dir().join("trees")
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

fn migrate_sqlite_bundle(name: &str) -> io::Result<()> {
    let source = PathBuf::from(name);
    let destination = data_file(name);
    if destination.exists() || !source.exists() {
        return Ok(());
    }

    let sidecars = [format!("{name}-wal"), format!("{name}-shm")];
    for sidecar in &sidecars {
        if data_file(sidecar).exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("Existe um arquivo SQLite auxiliar sem banco correspondente: {}", data_file(sidecar).display()),
            ));
        }
    }

    let mut moved = Vec::new();
    for sidecar in &sidecars {
        let old = PathBuf::from(sidecar);
        if old.exists() {
            let new = data_file(sidecar);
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
    migrate_sqlite_bundle("grifo.sqlite3")?;
    for name in [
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
