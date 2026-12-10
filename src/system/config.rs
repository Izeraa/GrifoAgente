//! Configuração do módulo Sistema: pasta autorizada e (futuramente) políticas locais.
//!
//! Esta configuração é independente da configuração de IA: pode ser salva, consultada e
//! alterada sem qualquer provedor, modelo ou chave de API.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Estado compartilhado da configuração do Sistema.
pub type SharedSystemConfig = Arc<RwLock<Option<SystemConfig>>>;

/// Configuração independente das capacidades locais do Grifo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemConfig {
    #[serde(default)]
    pub agent_folder: String,
}

impl SystemConfig {
    pub fn validate(mut self) -> Result<Self, String> {
        let raw = self.agent_folder.trim();
        if raw.is_empty() {
            return Err("Informe o caminho da pasta.".into());
        }
        let canonical = PathBuf::from(raw)
            .canonicalize()
            .map_err(|_| "A pasta informada não existe ou não pode ser acessada.".to_string())?;
        if !canonical.is_dir() {
            return Err("O caminho informado não é uma pasta.".into());
        }
        self.agent_folder = canonical.to_string_lossy().to_string();
        Ok(self)
    }

    pub fn public(&self) -> Value {
        json!({ "agent_folder": self.agent_folder })
    }
}

/// Lê a pasta autorizada atual sem expor o resto da configuração.
/// `None` quando o Sistema ainda não foi configurado.
pub async fn current_folder(state: &SharedSystemConfig) -> Option<String> {
    state
        .read()
        .await
        .as_ref()
        .map(|config| config.agent_folder.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_config_rejects_empty_folder() {
        let config = SystemConfig {
            agent_folder: String::new(),
        };

        assert!(config.validate().is_err());
    }

    #[test]
    fn system_config_rejects_missing_folder_and_files() {
        let missing = SystemConfig {
            agent_folder: "/caminho/que/nao/existe/grifo".into(),
        };
        assert!(missing.validate().is_err());

        let file = std::env::temp_dir().join(format!("grifo-sys-cfg-{}", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let not_dir = SystemConfig {
            agent_folder: file.to_string_lossy().into(),
        };
        assert!(not_dir.validate().is_err());
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn system_config_is_valid_without_any_ai_configuration() {
        let dir = std::env::temp_dir();
        let config = SystemConfig {
            agent_folder: dir.to_string_lossy().into(),
        };
        let valid = config.validate().unwrap();
        assert!(PathBuf::from(&valid.agent_folder).is_dir());
    }

    #[tokio::test]
    async fn current_folder_is_none_until_configured() {
        let state: SharedSystemConfig = Arc::new(RwLock::new(None));
        assert_eq!(current_folder(&state).await, None);
        *state.write().await = Some(SystemConfig {
            agent_folder: "/x".into(),
        });
        assert_eq!(current_folder(&state).await.as_deref(), Some("/x"));
    }
}
