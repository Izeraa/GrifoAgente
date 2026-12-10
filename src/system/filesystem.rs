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
    /// O caminho existe, mas não é um diretório.
    NotDirectory,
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
            PathError::NotDirectory => f.write_str("O caminho não é um diretório."),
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

/// Resultado estruturado de uma listagem do Sistema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileListing {
    /// Caminhos absolutos dos arquivos encontrados, ordenados.
    pub paths: Vec<String>,
    /// Total de arquivos que correspondem ao filtro, antes do limite.
    pub total: usize,
    /// Indica se parte dos resultados foi omitida pelo limite.
    pub truncated: bool,
    /// Falhas em subdiretórios; a listagem pode estar incompleta.
    pub warnings: Vec<String>,
}

/// Lista arquivos dentro da pasta autorizada sem seguir links simbólicos.
/// max_depth conta os níveis abaixo do diretório solicitado. O filtro aceita
/// os curingas * e ? no nome do arquivo. Diretórios de build e Git são ignorados.
pub fn list_files(
    root: &Path,
    requested: &str,
    pattern: Option<&str>,
    max_depth: usize,
    max_results: usize,
) -> Result<FileListing, PathError> {
    let root_text = root.to_string_lossy();
    let directory = resolve_inside(&root_text, requested)?;
    if !directory.is_dir() {
        return Err(PathError::NotDirectory);
    }

    let mut found = Vec::new();
    let mut total = 0usize;
    let mut warnings = Vec::new();
    collect_files(
        &directory,
        0,
        max_depth,
        pattern,
        max_results,
        &mut found,
        &mut total,
        &mut warnings,
    )?;
    let truncated = total > found.len();

    Ok(FileListing {
        truncated,
        paths: found,
        total,
        warnings,
    })
}

fn collect_files(
    directory: &Path,
    depth: usize,
    max_depth: usize,
    pattern: Option<&str>,
    max_results: usize,
    found: &mut Vec<String>,
    total: &mut usize,
    warnings: &mut Vec<String>,
) -> Result<(), PathError> {
    let entries = std::fs::read_dir(directory).map_err(|e| PathError::Io(e.to_string()))?;
    let mut entries = entries
        .filter_map(|entry| match entry {
            Ok(entry) => Some(entry),
            Err(error) => {
                warnings.push(error.to_string());
                None
            }
        })
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                warnings.push(format!("{}: {error}", entry.path().display()));
                continue;
            }
        };
        // Não seguir symlinks impede que uma subpasta escape da raiz autorizada.
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if matches!(name.as_ref(), "target" | ".git" | "node_modules") {
                continue;
            }
            if depth < max_depth {
                if let Err(error) = collect_files(
                    &entry.path(),
                    depth + 1,
                    max_depth,
                    pattern,
                    max_results,
                    found,
                    total,
                    warnings,
                ) {
                    warnings.push(format!("{}: {error}", entry.path().display()));
                }
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if pattern.is_some_and(|glob| !matches_file_name(glob, &name)) {
            continue;
        }
        *total = total.saturating_add(1);
        if max_results > 0 {
            let path = entry.path().to_string_lossy().into_owned();
            let index = found.binary_search(&path).unwrap_or_else(|index| index);
            if index < max_results {
                found.insert(index, path);
                if found.len() > max_results {
                    found.pop();
                }
            }
        }
    }
    Ok(())
}

/// Correspondência simples de glob para nome de arquivo (* e ?).
fn matches_file_name(pattern: &str, name: &str) -> bool {
    let pattern = pattern.chars().collect::<Vec<_>>();
    let name = name.chars().collect::<Vec<_>>();
    let mut row = vec![false; name.len() + 1];
    row[0] = true;
    for token in pattern {
        let mut next = vec![false; name.len() + 1];
        if token == '*' {
            next[0] = row[0];
            for index in 1..=name.len() {
                next[index] = row[index] || next[index - 1];
            }
        } else {
            for index in 1..=name.len() {
                next[index] = row[index - 1] && (token == '?' || token == name[index - 1]);
            }
        }
        row = next;
    }
    row[name.len()]
}
/// Resultado de uma leitura textual paginada do Sistema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFilePage {
    /// Caminho absoluto já validado dentro da pasta autorizada.
    pub path: String,
    /// Primeira linha retornada (base 1).
    pub start_line: usize,
    /// Última linha retornada (base 1, inclusiva; zero quando vazio).
    pub end_line: usize,
    /// Quantidade total de linhas do arquivo.
    pub total_lines: usize,
    /// Conteúdo da página, sem numeração visual.
    pub content: String,
    /// Indica que há linhas antes ou depois desta página.
    pub truncated: bool,
    /// Indica que o limite de bytes da página omitiu conteúdo.
    pub content_truncated: bool,
    /// Indica que ao menos uma linha retornada excedeu o limite individual.
    pub line_truncated: bool,
}

/// Lê uma página de um arquivo UTF-8 dentro da pasta autorizada.
///
/// A leitura integral é limitada por `max_bytes`; paginação limita o texto
/// entregue ao consumidor, não o tamanho máximo do arquivo carregado.
pub fn read_text_page(
    root: &Path,
    requested: &str,
    offset: usize,
    limit: usize,
    max_bytes: u64,
) -> Result<TextFilePage, PathError> {
    let file = resolve_file(root, requested, max_bytes)?;
    let bytes = std::fs::read(&file).map_err(|error| PathError::Io(error.to_string()))?;
    if bytes.len() as u64 > max_bytes {
        return Err(PathError::TooLarge {
            limit_bytes: max_bytes,
        });
    }
    let text = String::from_utf8(bytes)
        .map_err(|error| PathError::Io(format!("O arquivo não é UTF-8 válido: {error}")))?;
    let lines = text.lines().collect::<Vec<_>>();
    let total_lines = lines.len();
    let first = offset.saturating_sub(1).min(total_lines);
    let end = first.saturating_add(limit).min(total_lines);
    let content = lines[first..end].join("\n");
    Ok(TextFilePage {
        path: file.to_string_lossy().into_owned(),
        start_line: if first < end { first + 1 } else { 0 },
        end_line: end,
        total_lines,
        content,
        truncated: first > 0 || end < total_lines,
        content_truncated: false,
        line_truncated: false,
    })
}

/// Limites da leitura em streaming. O arquivo é percorrido em blocos de 64 KiB;
/// somente a página solicitada permanece em memória.
pub const STREAM_READ_CHUNK_BYTES: usize = 64 * 1024;
pub const STREAM_READ_MAX_FILE_BYTES: u64 = 50_000_000;
pub const STREAM_READ_MAX_PAGE_BYTES: usize = 64 * 1024;
pub const STREAM_READ_MAX_LINE_BYTES: usize = 16 * 1024;

/// Lê uma página sem carregar o arquivo inteiro na memória.
///
/// O arquivo é percorrido até o fim para contar linhas. A memória fica limitada
/// ao bloco de leitura, à linha selecionada (até max_line_bytes) e à página
/// (até max_page_bytes). A função de cancelamento é consultada a cada bloco.
pub fn read_text_page_streaming<F>(
    root: &Path,
    requested: &str,
    offset: usize,
    limit: usize,
    max_page_bytes: usize,
    max_line_bytes: usize,
    mut is_cancelled: F,
) -> Result<TextFilePage, PathError>
where
    F: FnMut() -> bool,
{
    use std::io::Read;

    if requested.trim().is_empty() {
        return Err(PathError::EmptyPath);
    }
    let file_path = resolve_inside(&root.to_string_lossy(), requested)?;
    let metadata = std::fs::metadata(&file_path).map_err(|error| PathError::Io(error.to_string()))?;
    if !metadata.is_file() {
        return Err(PathError::NotRegularFile);
    }
    if metadata.len() > STREAM_READ_MAX_FILE_BYTES {
        return Err(PathError::TooLarge {
            limit_bytes: STREAM_READ_MAX_FILE_BYTES,
        });
    }

    let mut file = std::fs::File::open(&file_path)
        .map_err(|error| PathError::Io(error.to_string()))?;
    let mut chunk = vec![0u8; STREAM_READ_CHUNK_BYTES];
    let mut line_buffer = Vec::with_capacity(max_line_bytes.min(4096));
    let mut scanned_bytes = 0u64;
    let mut line_overflow = false;
    let mut line_active = false;
    let mut total_lines = 0usize;
    let first_requested = offset.max(1);
    let last_requested = first_requested.saturating_add(limit);
    let mut selected_lines = Vec::new();
    let mut page_bytes = 0usize;
    let mut content_truncated = false;
    let mut line_truncated = false;
    let mut stop_collecting = limit == 0 || max_page_bytes == 0 || max_line_bytes == 0;

    loop {
        if is_cancelled() {
            return Err(PathError::Io("Leitura cancelada.".into()));
        }
        let count = file
            .read(&mut chunk)
            .map_err(|error| PathError::Io(error.to_string()))?;
        if count == 0 {
            break;
        }
        scanned_bytes = scanned_bytes.saturating_add(count as u64);
        if scanned_bytes > STREAM_READ_MAX_FILE_BYTES {
            return Err(PathError::TooLarge {
                limit_bytes: STREAM_READ_MAX_FILE_BYTES,
            });
        }

        for &byte in &chunk[..count] {
            if byte == b'\n' {
                finish_stream_line(
                    &mut line_buffer,
                    &mut line_overflow,
                    &mut line_active,
                    &mut total_lines,
                    first_requested,
                    last_requested,
                    max_page_bytes,
                    max_line_bytes,
                    &mut selected_lines,
                    &mut page_bytes,
                    &mut content_truncated,
                    &mut line_truncated,
                    &mut stop_collecting,
                )?;
            } else {
                line_active = true;
                if !line_overflow {
                    if line_buffer.len() < max_line_bytes {
                        line_buffer.push(byte);
                    } else {
                        line_overflow = true;
                    }
                }
            }
        }
    }

    if line_active {
        finish_stream_line(
            &mut line_buffer,
            &mut line_overflow,
            &mut line_active,
            &mut total_lines,
            first_requested,
            last_requested,
            max_page_bytes,
            max_line_bytes,
            &mut selected_lines,
            &mut page_bytes,
            &mut content_truncated,
            &mut line_truncated,
            &mut stop_collecting,
        )?;
    }

    let start_line = selected_lines.first().map(|(number, _)| *number).unwrap_or(0);
    let end_line = selected_lines.last().map(|(number, _)| *number).unwrap_or(0);
    let content = selected_lines
        .into_iter()
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join("\n");

    Ok(TextFilePage {
        path: file_path.to_string_lossy().into_owned(),
        start_line,
        end_line,
        total_lines,
        content,
        truncated: first_requested > 1 || last_requested <= total_lines,
        content_truncated,
        line_truncated,
    })
}

#[allow(clippy::too_many_arguments)]
fn finish_stream_line(
    line_buffer: &mut Vec<u8>,
    line_overflow: &mut bool,
    line_active: &mut bool,
    total_lines: &mut usize,
    first_requested: usize,
    last_requested: usize,
    max_page_bytes: usize,
    max_line_bytes: usize,
    selected_lines: &mut Vec<(usize, String)>,
    page_bytes: &mut usize,
    content_truncated: &mut bool,
    line_truncated: &mut bool,
    stop_collecting: &mut bool,
) -> Result<(), PathError> {
    let line_number = total_lines.saturating_add(1);
    *total_lines = line_number;
    if line_number >= first_requested && line_number < last_requested && !*stop_collecting {
        let mut bytes = std::mem::take(line_buffer);
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
        let mut line = if *line_overflow {
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::from_utf8(bytes)
                .map_err(|error| PathError::Io(format!("O arquivo não é UTF-8 válido: {error}")))?
        };
        if *line_overflow {
            *line_truncated = true;
            line.push_str(" … [linha cortada]");
        }
        let separator = usize::from(!selected_lines.is_empty());
        let required = line.len().saturating_add(separator);
        if page_bytes.saturating_add(required) <= max_page_bytes {
            *page_bytes += required;
            selected_lines.push((line_number, line));
        } else {
            *content_truncated = true;
            *stop_collecting = true;
        }
    }
    line_buffer.clear();
    *line_overflow = false;
    *line_active = false;
    if line_number >= last_requested {
        *stop_collecting = true;
    }
    let _ = max_line_bytes;
    Ok(())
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
    fn lists_files_inside_root_with_depth_and_pattern_limits() {
        let tmp = TempRoot::new("listing");
        let root = PathBuf::from(tmp.workspace());
        let listing_root = root.join("listing");
        std::fs::create_dir_all(listing_root.join("nested/deeper")).unwrap();
        std::fs::write(listing_root.join("nested/lib.rs"), "pub fn lib() {}").unwrap();
        std::fs::write(listing_root.join("nested/deeper/main.rs"), "fn main() {}").unwrap();
        std::fs::write(listing_root.join("readme.md"), "readme").unwrap();
        let listing = list_files(&root, "listing", Some("*.rs"), 2, 1).unwrap();
        assert_eq!(listing.total, 2);
        assert_eq!(listing.paths.len(), 1);
        assert!(listing.truncated);
        assert!(listing.paths[0].ends_with("nested/deeper/main.rs"));
        let shallow = list_files(&root, "listing", None, 1, 20).unwrap();
        assert_eq!(shallow.total, 2);
        assert!(shallow.paths.iter().any(|path| path.ends_with("readme.md")));
        assert!(shallow
            .paths
            .iter()
            .any(|path| path.ends_with("nested/lib.rs")));
    }

    #[test]
    fn listing_refuses_paths_outside_root_and_non_directories() {
        let tmp = TempRoot::new("listing-boundary");
        let root = PathBuf::from(tmp.workspace());
        assert_eq!(
            list_files(&root, "../secret.txt", None, 3, 20),
            Err(PathError::OutsideRoot)
        );
        assert_eq!(
            list_files(&root, "src/main.rs", None, 3, 20),
            Err(PathError::NotDirectory)
        );
    }

    #[cfg(unix)]
    #[test]
    fn listing_does_not_follow_symlink_directories() {
        let tmp = TempRoot::new("listing-symlink");
        let root = PathBuf::from(tmp.workspace());
        std::os::unix::fs::symlink(tmp.0.join("secret.txt"), root.join("outside-link")).unwrap();
        let listing = list_files(&root, ".", None, 3, 20).unwrap();
        assert!(listing
            .paths
            .iter()
            .all(|path| !path.contains("outside-link")));
    }
    #[test]
    fn reads_text_pages_with_line_numbers_and_limits() {
        let tmp = TempRoot::new("read-page");
        let root = PathBuf::from(tmp.workspace());
        let file = root.join("page.txt");
        std::fs::write(&file, "alpha\nbeta\ngamma\ndelta\n").unwrap();

        let page = read_text_page(&root, "page.txt", 2, 2, MAX_FILE_BYTES).unwrap();
        assert_eq!(page.start_line, 2);
        assert_eq!(page.end_line, 3);
        assert_eq!(page.total_lines, 4);
        assert_eq!(page.content, "beta\ngamma");
        assert!(page.truncated);

        let last = read_text_page(&root, "page.txt", 4, 10, MAX_FILE_BYTES).unwrap();
        assert_eq!(last.start_line, 4);
        assert_eq!(last.end_line, 4);
        assert_eq!(last.content, "delta");
        assert!(last.truncated);

        let empty = read_text_page(&root, "page.txt", 99, 10, MAX_FILE_BYTES).unwrap();
        assert_eq!(empty.start_line, 0);
        assert_eq!(empty.end_line, 4);
        assert_eq!(empty.content, "");
        assert!(empty.truncated);
    }

    #[test]
    fn text_page_rejects_outside_paths_large_files_and_invalid_utf8() {
        let tmp = TempRoot::new("read-page-errors");
        let root = PathBuf::from(tmp.workspace());
        std::fs::write(root.join("large.txt"), "123456").unwrap();
        std::fs::write(root.join("binary.txt"), [0xff, 0xfe]).unwrap();

        assert_eq!(
            read_text_page(&root, "../secret.txt", 1, 10, MAX_FILE_BYTES),
            Err(PathError::OutsideRoot)
        );
        assert_eq!(
            read_text_page(&root, "large.txt", 1, 10, 3),
            Err(PathError::TooLarge { limit_bytes: 3 })
        );
        assert!(matches!(
            read_text_page(&root, "binary.txt", 1, 10, MAX_FILE_BYTES),
            Err(PathError::Io(message)) if message.contains("UTF-8")
        ));
    }

    #[test]
    fn streaming_reader_pages_large_text_without_losing_blank_lines() {
        let tmp = TempRoot::new("stream-page");
        let root = PathBuf::from(tmp.workspace());
        std::fs::write(root.join("stream.txt"), "zero\nalpha\n\nbeta\nlast").unwrap();

        let page = read_text_page_streaming(
            &root,
            "stream.txt",
            2,
            3,
            STREAM_READ_MAX_PAGE_BYTES,
            STREAM_READ_MAX_LINE_BYTES,
            || false,
        )
        .unwrap();

        assert_eq!(page.start_line, 2);
        assert_eq!(page.end_line, 4);
        assert_eq!(page.total_lines, 5);
        assert_eq!(page.content, "alpha\n\nbeta");
        assert!(page.truncated);
        assert!(!page.content_truncated);
        assert!(!page.line_truncated);
    }

    #[test]
    fn streaming_reader_limits_page_and_individual_line_memory() {
        let tmp = TempRoot::new("stream-limits");
        let root = PathBuf::from(tmp.workspace());
        std::fs::write(root.join("long.txt"), "abcdefgh\nnext").unwrap();

        let page = read_text_page_streaming(
            &root,
            "long.txt",
            1,
            2,
            100,
            4,
            || false,
        )
        .unwrap();
        assert!(page.line_truncated);
        assert!(page.content.contains("abcd … [linha cortada]"));

        std::fs::write(root.join("page.txt"), "one\ntwo\nthree").unwrap();
        let limited = read_text_page_streaming(&root, "page.txt", 1, 3, 5, 20, || false).unwrap();
        assert_eq!(limited.content, "one");
        assert!(limited.content_truncated);
        assert_eq!(limited.total_lines, 3);
    }

    #[test]
    fn streaming_reader_handles_files_larger_than_the_legacy_limit() {
        let tmp = TempRoot::new("stream-large");
        let root = PathBuf::from(tmp.workspace());
        let content = "row\\n".repeat(60_000);
        assert!(content.len() as u64 > MAX_FILE_BYTES);
        std::fs::write(root.join("large.txt"), content).unwrap();

        let page = read_text_page_streaming(
            &root,
            "large.txt",
            59_999,
            2,
            STREAM_READ_MAX_PAGE_BYTES,
            STREAM_READ_MAX_LINE_BYTES,
            || false,
        )
        .unwrap();

        assert_eq!(page.start_line, 59_999);
        assert_eq!(page.end_line, 60_000);
        assert_eq!(page.total_lines, 60_000);
        assert_eq!(page.content, "row\\nrow");
        assert!(!page.truncated);
    }

    #[test]
    fn streaming_reader_checks_cancellation_between_chunks() {
        let tmp = TempRoot::new("stream-cancel");
        let root = PathBuf::from(tmp.workspace());
        let result = read_text_page_streaming(
            &root,
            "src/main.rs",
            1,
            10,
            STREAM_READ_MAX_PAGE_BYTES,
            STREAM_READ_MAX_LINE_BYTES,
            || true,
        );
        assert!(matches!(result, Err(PathError::Io(message)) if message.contains("cancelada")));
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
