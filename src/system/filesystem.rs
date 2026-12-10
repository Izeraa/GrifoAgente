//! Capacidades de arquivo do módulo Sistema.
//!
//! Este é o único lugar onde o Grifo decide se um caminho pedido está dentro da pasta
//! autorizada. A API HTTP (`server.rs`), as ferramentas da Single IA e qualquer outro
//! consumidor interno (Tree, AntHAT, Sentinela, Orquestrador) devem chamar estas funções
//! em vez de implementar a própria política de caminhos.
//!
//! Regras mantidas:
//! - o caminho é canonicalizado no momento da operação (resolve `..` e links simbólicos);
//! - o resultado precisa continuar dentro da pasta autorizada;
//! - nada aqui depende de provedor, modelo ou chave de IA.

use std::fmt;
use std::path::{Path, PathBuf};

/// Limite padrão de leitura/edição de um único arquivo (200 KB).
pub const MAX_FILE_BYTES: u64 = 200_000;

/// Motivo pelo qual um caminho foi recusado. Cada consumidor traduz para o seu formato
/// (resposta HTTP, erro de ferramenta de IA, etc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    /// A pasta autorizada não existe mais ou não pode ser acessada.
    RootUnavailable,
    /// O chamador não informou nenhum caminho.
    EmptyPath,
    /// O caminho não existe dentro da pasta autorizada.
    NotFound,
    /// O caminho resolvido (após `..` e links simbólicos) fica fora da pasta autorizada.
    OutsideRoot,
    /// O caminho existe, mas não é um arquivo regular.
    NotRegularFile,
    /// O arquivo excede o limite de tamanho da operação.
    TooLarge { limit_bytes: u64 },
    /// Falha de E/S ao consultar o arquivo.
    Io(String),
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PathError::RootUnavailable => f.write_str("A pasta autorizada não existe mais."),
            PathError::EmptyPath => f.write_str("Informe o caminho do arquivo."),
            PathError::NotFound => f.write_str("Caminho não encontrado."),
            PathError::OutsideRoot => f.write_str("Esse caminho está fora da pasta autorizada."),
            PathError::NotRegularFile => f.write_str("O caminho não é um arquivo regular."),
            PathError::TooLarge { limit_bytes } => {
                write!(f, "Arquivo excede o limite de {} KB.", limit_bytes / 1000)
            }
            PathError::Io(detail) => write!(f, "Não foi possível consultar o arquivo: {detail}"),
        }
    }
}

impl std::error::Error for PathError {}

/// Junta o caminho pedido à pasta autorizada e garante que o resultado continua dentro
/// dela (bloqueia `../` e links simbólicos para fora). O caminho precisa existir.
///
/// Aceita caminho absoluto desde que comece na pasta autorizada (é o que a listagem
/// mostra e o que os modelos costumam usar). Qualquer outro caminho é tratado como
/// relativo à pasta autorizada.
pub fn resolve_inside(root: &str, requested: &str) -> Result<PathBuf, PathError> {
    let root = PathBuf::from(root)
        .canonicalize()
        .map_err(|_| PathError::RootUnavailable)?;

    let requested = requested.trim();
    let joined = if Path::new(requested).starts_with(&root) {
        PathBuf::from(requested)
    } else {
        root.join(requested.trim_start_matches('/'))
    };
    let full = joined.canonicalize().map_err(|_| PathError::NotFound)?;

    if !full.starts_with(&root) {
        return Err(PathError::OutsideRoot);
    }

    Ok(full)
}

/// Como [`resolve_inside`], mas exige um arquivo regular com no máximo `max_bytes`.
/// É a validação usada antes de ler ou alterar o conteúdo de um arquivo.
pub fn resolve_file(root: &Path, requested: &str, max_bytes: u64) -> Result<PathBuf, PathError> {
    if requested.trim().is_empty() {
        return Err(PathError::EmptyPath);
    }
    let file = resolve_inside(&root.to_string_lossy(), requested)?;
    let metadata = std::fs::metadata(&file).map_err(|e| PathError::Io(e.to_string()))?;
    if !metadata.is_file() {
        return Err(PathError::NotRegularFile);
    }
    if metadata.len() > max_bytes {
        return Err(PathError::TooLarge {
            limit_bytes: max_bytes,
        });
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(name: &str) -> Self {
            let unique = format!(
                "grifo-fs-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let root = std::env::temp_dir().join(unique);
            std::fs::create_dir_all(root.join("workspace/src")).unwrap();
            std::fs::write(root.join("workspace/src/main.rs"), "fn main() {}").unwrap();
            std::fs::write(root.join("secret.txt"), "fora da pasta").unwrap();
            TempRoot(root)
        }

        fn workspace(&self) -> String {
            self.0.join("workspace").to_string_lossy().into()
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolves_relative_and_absolute_paths_inside_the_folder() {
        let tmp = TempRoot::new("inside");
        let root = tmp.workspace();
        let relative = resolve_inside(&root, "src/main.rs").unwrap();
        assert!(relative.ends_with("src/main.rs"));

        let absolute = resolve_inside(&root, &relative.to_string_lossy()).unwrap();
        assert_eq!(relative, absolute);

        // Barra inicial é tratada como relativa à pasta autorizada.
        let leading_slash = resolve_inside(&root, "/src/main.rs").unwrap();
        assert_eq!(relative, leading_slash);

        // Vazio = a própria pasta.
        let itself = resolve_inside(&root, "").unwrap();
        assert!(itself.is_dir());
    }

    #[test]
    fn blocks_parent_traversal() {
        let tmp = TempRoot::new("traversal");
        let root = tmp.workspace();
        assert_eq!(
            resolve_inside(&root, "../secret.txt"),
            Err(PathError::OutsideRoot)
        );
        assert_eq!(
            resolve_inside(&root, "src/../../secret.txt"),
            Err(PathError::OutsideRoot)
        );
    }

    #[test]
    fn absolute_paths_outside_the_folder_never_leave_it() {
        let tmp = TempRoot::new("absolute");
        let root = tmp.workspace();
        let outside = tmp.0.join("secret.txt");
        // Um caminho absoluto fora da pasta é reinterpretado como relativo e não existe lá.
        let result = resolve_inside(&root, &outside.to_string_lossy());
        assert!(matches!(
            result,
            Err(PathError::NotFound) | Err(PathError::OutsideRoot)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn blocks_symlinks_that_escape_the_folder() {
        let tmp = TempRoot::new("symlink");
        let root = tmp.workspace();
        std::os::unix::fs::symlink(tmp.0.join("secret.txt"), tmp.0.join("workspace/link.txt"))
            .unwrap();
        assert_eq!(
            resolve_inside(&root, "link.txt"),
            Err(PathError::OutsideRoot)
        );
    }

    #[test]
    fn reports_missing_path_and_missing_root() {
        let tmp = TempRoot::new("missing");
        let root = tmp.workspace();
        assert_eq!(
            resolve_inside(&root, "nao-existe.rs"),
            Err(PathError::NotFound)
        );
        assert_eq!(
            resolve_inside("/pasta/que/nao/existe/grifo", "x"),
            Err(PathError::RootUnavailable)
        );
    }

    #[test]
    fn resolve_file_requires_a_regular_file_within_the_limit() {
        let tmp = TempRoot::new("file");
        let root = PathBuf::from(tmp.workspace());

        assert!(resolve_file(&root, "src/main.rs", MAX_FILE_BYTES).is_ok());
        assert_eq!(
            resolve_file(&root, "   ", MAX_FILE_BYTES),
            Err(PathError::EmptyPath)
        );
        assert_eq!(
            resolve_file(&root, "src", MAX_FILE_BYTES),
            Err(PathError::NotRegularFile)
        );
        assert_eq!(
            resolve_file(&root, "src/main.rs", 4),
            Err(PathError::TooLarge { limit_bytes: 4 })
        );
        assert_eq!(
            resolve_file(&root, "../secret.txt", MAX_FILE_BYTES),
            Err(PathError::OutsideRoot)
        );
    }
}
