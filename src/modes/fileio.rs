//! E/S de arquivos compartilhada pelos modos DIF e LEGO: leitura dentro da pasta autorizada e
//! gravação atômica com backup. Toda resolução de caminho passa por `system::filesystem`.

use std::path::{Path, PathBuf};

use crate::system::filesystem::{self, MAX_FILE_BYTES};

fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// Lê um arquivo de texto UTF-8 existente dentro da pasta autorizada.
pub fn read_text(root: &Path, requested: &str) -> Result<(PathBuf, String), String> {
    let file =
        filesystem::resolve_file(root, requested, MAX_FILE_BYTES).map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&file)
        .map_err(|_| "O arquivo não é texto UTF-8 legível.".to_string())?;
    Ok((file, text))
}

/// Resolve o destino de uma gravação: um arquivo existente ou um nome novo cuja pasta já
/// existe dentro da pasta autorizada.
pub fn resolve_target(root: &Path, requested: &str) -> Result<PathBuf, String> {
    let requested = requested.trim();
    if requested.is_empty() {
        return Err("Informe o caminho do arquivo.".into());
    }
    if let Ok(existing) = filesystem::resolve_file(root, requested, u64::MAX) {
        return Ok(existing);
    }
    let (parent, name) = match requested.rfind('/') {
        Some(i) => (&requested[..i], &requested[i + 1..]),
        None => ("", requested),
    };
    if name.is_empty() || name == "." || name == ".." || name.contains(['\\', '\0']) {
        return Err("Nome de arquivo inválido.".into());
    }
    let root_text = root.to_string_lossy();
    let parent_dir = filesystem::resolve_inside(&root_text, parent).map_err(|e| e.to_string())?;
    if !parent_dir.is_dir() {
        return Err("A pasta de destino não existe dentro da pasta autorizada.".into());
    }
    let target = parent_dir.join(name);
    if target.exists() {
        return Err("O destino existe mas não é um arquivo regular da pasta autorizada.".into());
    }
    Ok(target)
}

/// Grava `content` de forma atômica (temporário + rename). Se o arquivo já existe, cria antes
/// `<arquivo>.bak.<carimbo>` e preserva as permissões. Devolve o caminho do backup, se houve.
pub fn write_atomic(file: &Path, content: &str) -> Result<Option<PathBuf>, String> {
    let stamp = stamp();
    let existing = std::fs::metadata(file).ok().filter(|m| m.is_file());
    let backup = if existing.is_some() {
        let backup = PathBuf::from(format!("{}.bak.{}", file.to_string_lossy(), stamp));
        std::fs::copy(file, &backup).map_err(|e| format!("Falha ao criar backup: {e}"))?;
        Some(backup)
    } else {
        None
    };
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("arquivo");
    let temp = file.with_file_name(format!(".grifo-{name}-{stamp}.tmp"));
    let cleanup = |e: std::io::Error, what: &str| {
        let _ = std::fs::remove_file(&temp);
        format!("{what}: {e}")
    };
    std::fs::write(&temp, content.as_bytes()).map_err(|e| cleanup(e, "Falha ao gravar"))?;
    if let Some(meta) = &existing {
        std::fs::set_permissions(&temp, meta.permissions())
            .map_err(|e| cleanup(e, "Falha ao preservar permissões"))?;
    }
    std::fs::rename(&temp, file).map_err(|e| cleanup(e, "Falha ao substituir o arquivo"))?;
    Ok(backup)
}

#[cfg(test)]
pub fn scratch_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "grifo-modes-{label}-{}-{}",
        std::process::id(),
        stamp()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_must_stay_inside_root() {
        let dir = scratch_dir("target");
        std::fs::create_dir(dir.join("sub")).unwrap();
        assert!(resolve_target(&dir, "novo.rs").is_ok());
        assert!(resolve_target(&dir, "sub/novo.rs").is_ok());
        assert!(resolve_target(&dir, "../fora.rs").is_err());
        assert!(resolve_target(&dir, "sub/../../fora.rs").is_err());
        assert!(resolve_target(&dir, "nao_existe/novo.rs").is_err());
        assert!(resolve_target(&dir, "").is_err());
        assert!(resolve_target(&dir, "sub/..").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_atomic_backs_up_and_leaves_no_temp() {
        let dir = scratch_dir("atomic");
        let file = dir.join("a.txt");
        assert_eq!(write_atomic(&file, "um").unwrap(), None);
        let backup = write_atomic(&file, "dois").unwrap().expect("backup");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "dois");
        assert_eq!(std::fs::read_to_string(backup).unwrap(), "um");
        let temps = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(temps, 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
