
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    pub llamafile_url: String,
    pub agent_folder: String,
}

impl AgentConfig {
    pub fn validate(mut self) -> Result<Self, String> {
        self.llamafile_url = self.llamafile_url.trim().trim_end_matches('/').to_string();
        self.agent_folder = self.agent_folder.trim().to_string();

        // Validar endereço HTTP
        if !(self.llamafile_url.starts_with("http://")
            || self.llamafile_url.starts_with("https://"))
        {
            return Err("O endereço precisa começar com http:// ou https://".into());
        }

        if !self.llamafile_url.ends_with("/v1") {
            return Err("O endereço do Llamafile precisa terminar em /v1".into());
        }

        // Validar pasta
        let path = PathBuf::from(&self.agent_folder);

        let canonical = path
        .canonicalize()
        .map_err(|_| "A pasta informada não existe.".to_string())?;

        if !canonical.is_dir() {
            return Err("O caminho informado não é uma pasta.".into());
        }

        self.agent_folder = canonical.to_string_lossy().to_string();

        Ok(self)
    }
}
