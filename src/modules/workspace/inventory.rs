//! Inventário leve e limitado da pasta autorizada do projeto.
use crate::{
    config::SystemConfig,
    core::{scheduler::TaskHandler, task::TaskClass},
    server::SharedSystemConfig,
};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct InventoryHandler {
    config: SharedSystemConfig,
}

impl InventoryHandler {
    pub fn new(config: SharedSystemConfig) -> Self {
        Self { config }
    }
}

#[async_trait]
impl TaskHandler for InventoryHandler {
    async fn execute(&self, _payload: Value) -> Result<Value, String> {
        let config: SystemConfig = self.config.read().await.clone().ok_or_else(|| {
            "Configure a pasta de trabalho antes de solicitar o inventário.".to_string()
        })?;
        let root = PathBuf::from(config.agent_folder)
            .canonicalize()
            .map_err(|_| "A pasta de trabalho não está disponível.".to_string())?;
        tokio::task::spawn_blocking(move || scan_workspace(root))
            .await
            .map_err(|_| "A tarefa de inventário foi interrompida.".to_string())?
    }
}

fn scan_workspace(root: PathBuf) -> Result<Value, String> {
    const MAX_FILES: usize = 3000;
    const MAX_DEPTH: usize = 16;
    let mut pending = vec![(root.clone(), 0usize)];
    let mut files = 0usize;
    let mut directories = 0usize;
    let mut total_bytes = 0u64;
    let mut extensions: HashMap<String, usize> = HashMap::new();
    let skipped = [".git", "target", "node_modules", "vendor", ".cache"];

    while let Some((dir, depth)) = pending.pop() {
        if depth > MAX_DEPTH || files >= MAX_FILES {
            continue;
        }
        let entries = fs::read_dir(&dir)
            .map_err(|_| "Não foi possível ler uma pasta do projeto.".to_string())?;
        for entry in entries.flatten() {
            if files >= MAX_FILES {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if skipped.contains(&name.as_str()) {
                continue;
            }
            let file_type = match entry.file_type() {
                Ok(value) => value,
                Err(_) => continue,
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                directories += 1;
                pending.push((entry.path(), depth + 1));
            } else if file_type.is_file() {
                files += 1;
                total_bytes =
                    total_bytes.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
                let extension = Path::new(&name)
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("[sem extensão]")
                    .to_lowercase();
                *extensions.entry(extension).or_insert(0) += 1;
            }
        }
    }

    let mut extension_list: Vec<(String, usize)> = extensions.into_iter().collect();
    extension_list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let truncated = files >= MAX_FILES || !pending.is_empty();
    Ok(json!({
        "root": root.to_string_lossy(),
        "files": files,
        "directories": directories,
        "total_bytes": total_bytes,
        "extensions": extension_list.into_iter().take(20).map(|(extension,count)| json!({"extension":extension,"count":count})).collect::<Vec<_>>(),
        "truncated": truncated,
        "limits": {"max_files":MAX_FILES,"max_depth":MAX_DEPTH}
    }))
}

pub fn handler(config: SharedSystemConfig) -> Arc<dyn TaskHandler> {
    Arc::new(InventoryHandler::new(config))
}

pub fn task_class() -> TaskClass {
    TaskClass::Io
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanner_counts_files_and_skips_build_directories() {
        let root = std::env::temp_dir().join(format!("grifo-inventory-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        fs::write(root.join("target/ignored"), "ignored").unwrap();
        let result = scan_workspace(root.clone()).unwrap();
        assert_eq!(result["files"], 1);
        let _ = fs::remove_dir_all(root);
    }
}
