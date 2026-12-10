use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

fn default_provider() -> String {
    "llamafile".to_string()
}

/// Fonte do modelo. Todas falam o protocolo OpenAI (/chat/completions):
///  - "llamafile": servidor Llamafile (geralmente no celular), sem chave
///  - "ollama":    Ollama (http://localhost:11434/v1), exige o nome do modelo
///  - "openai":    ChatGPT / API da OpenAI            (API Key)
///  - "anthropic": Claude (camada compatível da API)  (API Key)
///  - "deepseek":  DeepSeek                           (API Key)
///  - "nvidia":    NVIDIA NIM (build.nvidia.com)      (API Key)
///  - "remote":    qualquer outra API compatível com OpenAI (OpenRouter, Groq...)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    #[serde(default = "default_provider")]
    pub provider: String,
    /// Aceita também o campo antigo `llamafile_url` do grifo-config.json
    #[serde(default, alias = "llamafile_url")]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub agent_folder: String,
}

/// Endereço padrão de cada fonte (o campo pode ficar vazio).
fn preset_url(provider: &str) -> Option<&'static str> {
    match provider {
        "ollama" => Some("http://localhost:11434/v1"),
        "openai" => Some("https://api.openai.com/v1"),
        "anthropic" => Some("https://api.anthropic.com/v1"),
        "deepseek" => Some("https://api.deepseek.com"),
        "nvidia" => Some("https://integrate.api.nvidia.com/v1"),
        _ => None,
    }
}

impl AgentConfig {
    pub fn label(&self) -> &'static str {
        match self.provider.as_str() {
            "ollama" => "Ollama",
            "openai" => "a OpenAI (ChatGPT)",
            "anthropic" => "o Claude",
            "deepseek" => "o DeepSeek",
            "nvidia" => "a NVIDIA",
            "remote" => "o modelo remoto",
            "llamafile" => "o Llamafile",
            _ => "o provedor configurado",
        }
    }

    /// Nome do modelo enviado à API ("local" é o que o Llamafile espera).
    pub fn model_id(&self) -> String {
        let m = self.model.trim();
        if m.is_empty() {
            "local".to_string()
        } else {
            m.to_string()
        }
    }

    /// Chave usada nas chamadas (o Yoagent não aceita chave vazia).
    pub fn api_key_or_dummy(&self) -> String {
        if self.api_key.trim().is_empty() {
            self.provider.clone()
        } else {
            self.api_key.trim().to_string()
        }
    }

    /// Versão segura para enviar ao navegador: a API Key nunca sai do servidor.
    pub fn public(&self) -> Value {
        json!({
            "provider": self.provider,
            "base_url": self.base_url,
            "model": self.model,
            "agent_folder": self.agent_folder,
            "api_key_set": !self.api_key.trim().is_empty()
        })
    }

    pub fn validate(mut self) -> Result<Self, String> {
        self.provider = self.provider.trim().to_lowercase();
        if !matches!(
            self.provider.as_str(),
            "llamafile" | "ollama" | "remote" | "openai" | "anthropic" | "deepseek" | "nvidia"
        ) {
            return Err("Fonte do modelo inválida.".into());
        }
        self.base_url = self.base_url.trim().trim_end_matches('/').to_string();
        self.api_key = self.api_key.trim().to_string();
        self.model = self.model.trim().to_string();
        self.agent_folder = self.agent_folder.trim().to_string();

        if self.base_url.is_empty() {
            if let Some(url) = preset_url(&self.provider) {
                self.base_url = url.to_string();
            }
        }
        if !(self.base_url.starts_with("http://") || self.base_url.starts_with("https://")) {
            return Err("O endereço precisa começar com http:// ou https://".into());
        }

        match self.provider.as_str() {
            "llamafile" => {
                if !self.base_url.ends_with("/v1") {
                    return Err("O endereço do Llamafile precisa terminar em /v1".into());
                }
            }
            "ollama" => {
                if !self.base_url.ends_with("/v1") {
                    return Err("O endereço do Ollama precisa terminar em /v1 (ex.: http://localhost:11434/v1)".into());
                }
                if self.model.is_empty() {
                    return Err("Informe o nome do modelo do Ollama (ex.: llama3.2).".into());
                }
            }
            _ => {
                let local = self.base_url.starts_with("http://localhost")
                    || self.base_url.starts_with("http://127.0.0.1");
                if !(self.base_url.starts_with("https://") || local) {
                    return Err("Modelo remoto com API Key precisa usar https://".into());
                }
                if self.api_key.is_empty() {
                    return Err("Informe a API Key.".into());
                }
                if self.model.is_empty() {
                    return Err("Informe o nome do modelo.".into());
                }
            }
        }

        // A configuração da IA não depende de uma pasta local autorizada.
        // O campo agent_folder permanece apenas para compatibilidade com o JSON legado.
        Ok(self)
    }
}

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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_config_is_valid_without_authorized_folder() {
        let config = AgentConfig {
            provider: "llamafile".into(),
            base_url: "http://127.0.0.1:8080/v1".into(),
            api_key: String::new(),
            model: String::new(),
            agent_folder: String::new(),
        };

        assert!(config.validate().is_ok());
    }

    #[test]
    fn system_config_rejects_empty_folder() {
        let config = SystemConfig {
            agent_folder: String::new(),
        };

        assert!(config.validate().is_err());
    }
}
