//! Módulo Sistema: tudo que fala com o computador local.
//!
//! Responsabilidades: pasta autorizada, resolução segura de caminhos, leitura/escrita de
//! arquivos, inventário e projetos, Git, índice de símbolos e Tree.
//!
//! Regra de dependência: este módulo **não conhece** `crate::intelligence` nem
//! `crate::server`. Ele funciona com todas as IAs desligadas. Quem precisa de uma
//! capacidade local (Single IA, Orquestrador, Tree, Sentinela, AntHAT, API HTTP) pede a
//! operação a este módulo; ele valida o escopo e executa.

pub mod config;
pub mod filesystem;
pub mod git;
pub mod git_history;
pub mod symbols;
pub mod tree;
pub mod workspace;

#[cfg(test)]
mod architecture_tests {
    use std::path::{Path, PathBuf};

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    /// O Sistema nunca pode depender das Inteligências nem do servidor HTTP.
    #[test]
    fn system_module_does_not_depend_on_intelligence_or_server() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/system");
        let this_file = root.join("mod.rs");
        let forbidden = [
            concat!("crate::", "intelligence"),
            concat!("crate::", "server"),
        ];
        let mut files = Vec::new();
        rust_files(&root, &mut files);

        let mut violations = Vec::new();
        for file in files.into_iter().filter(|f| f != &this_file) {
            let text = std::fs::read_to_string(&file).unwrap();
            for needle in forbidden {
                if text.contains(needle) {
                    violations.push(format!("{} usa {needle}", file.display()));
                }
            }
        }
        assert!(
            violations.is_empty(),
            "O módulo Sistema não pode depender de IA/servidor: {violations:?}"
        );
    }
}
