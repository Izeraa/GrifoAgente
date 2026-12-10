//! Chamada simples (sem streaming) ao modelo configurado: Llamafile, Ollama ou remoto.
use crate::intelligence::config::AgentConfig;
use serde_json::{json, Value};
use std::time::Duration;

pub async fn complete(
    config: &AgentConfig,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<String, String> {
    // Uma seleção explícita do usuário nunca pode ser ignorada silenciosamente.
    // Sem IA principal, o seletor retorna None e preservamos a configuração recebida.
    let selected = crate::intelligence::providers::runtime::select().await?;
    let config = selected.as_ref().unwrap_or(config);
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    let body = json!({
        "model": config.model_id(),
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ],
        "temperature": 0.1,
        "max_tokens": max_tokens,
        "stream": false
    });
    let mut request = reqwest::Client::new()
        .post(&url)
        .timeout(Duration::from_secs(300))
        .json(&body);
    if !config.api_key.trim().is_empty() {
        request = request.bearer_auth(config.api_key.trim());
    }
    let response = request
        .send()
        .await
        .map_err(|e| format!("Não foi possível falar com {}: {}", config.label(), e))?;
    let status = response.status();
    let data: Value = response
        .json()
        .await
        .map_err(|_| format!("Resposta inválida de {} (HTTP {}).", config.label(), status))?;
    if !status.is_success() {
        let msg = data["error"]["message"]
            .as_str()
            .unwrap_or("erro desconhecido");
        return Err(format!(
            "{} respondeu HTTP {}: {}",
            config.label(),
            status,
            msg
        ));
    }
    data["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "O modelo não devolveu texto.".to_string())
}
