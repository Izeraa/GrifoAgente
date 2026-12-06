//! Seleção de uma conexão cadastrada para uso real pelo chat.
//! A política inicial é conservadora: conexões locais são elegíveis; conexões
//! remotas só entram quando o usuário as marcou explicitamente como gratuitas.
//! Planos pagos e custos desconhecidos não são usados automaticamente.
use crate::{config::AgentConfig, database};
use std::{collections::HashMap, time::Duration};

fn local_http(url: &reqwest::Url) -> bool {
    url.scheme() == "http"
        && matches!(url.host_str(), Some("localhost") | Some("127.0.0.1") | Some("::1"))
}

fn eligible(record: &database::ProviderConnectionRecord) -> bool {
    record.enabled
        && !record.model.trim().is_empty()
        && (record.kind == "local" || record.access_tier == "free")
}

fn safe_endpoint(raw: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(raw) else { return false };
    (url.scheme() == "https" || local_http(&url))
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

async fn secrets() -> Result<HashMap<String, String>, String> {
    match tokio::fs::read_to_string(crate::storage::paths::data_file("grifo-secrets.json")).await {
        Ok(data) => serde_json::from_str(&data)
            .map_err(|_| "O arquivo local de credenciais está inválido.".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(HashMap::new()),
        Err(_) => Err("Não foi possível ler as credenciais locais.".to_string()),
    }
}

/// Retorna a conexão elegível de maior prioridade. A lista SQLite já vem
/// ordenada por prioridade decrescente e ID crescente. None preserva a
/// configuração legada do usuário.
pub async fn select(legacy: &AgentConfig) -> Result<Option<AgentConfig>, String> {
    let records = tokio::task::spawn_blocking(database::list_provider_connections)
        .await
        .map_err(|_| "Falha ao consultar conexões cadastradas.".to_string())?
        .map_err(|_| "Falha ao consultar conexões cadastradas no SQLite.".to_string())?;
    let secrets = secrets().await?;

    for record in records.iter().filter(|record| eligible(record)) {
        if !safe_endpoint(&record.base_url) {
            continue;
        }
        let key = secrets.get(&record.secret_ref).cloned().unwrap_or_default();
        if record.kind != "local" && key.is_empty() {
            continue;
        }
        let parsed = reqwest::Url::parse(&record.base_url).ok();
        if key.len() > 0 && parsed.as_ref().is_some_and(|url| !url.scheme().eq("https") && !local_http(url)) {
            continue;
        }
        return Ok(Some(AgentConfig {
            provider: record.provider.clone(),
            base_url: record.base_url.clone(),
            api_key: key,
            model: record.model.clone(),
            agent_folder: legacy.agent_folder.clone(),
        }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: &str, tier: &str, enabled: bool, model: &str) -> database::ProviderConnectionRecord {
        database::ProviderConnectionRecord {
            id: 1, name: "teste".into(), provider: "ollama".into(), kind: kind.into(),
            base_url: "http://localhost:11434/v1".into(), model: model.into(),
            access_tier: tier.into(), enabled, priority: 0, secret_ref: String::new(),
        }
    }

    #[test]
    fn conexao_local_elegivel_mesmo_com_custo_desconhecido() {
        assert!(eligible(&record("local", "unknown", true, "qwen2.5:1.5b")));
    }

    #[test]
    fn remoto_pago_ou_desconhecido_nao_e_automatico() {
        assert!(!eligible(&record("direct", "paid", true, "model")));
        assert!(!eligible(&record("direct", "unknown", true, "model")));
    }

    #[test]
    fn conexao_desabilitada_ou_sem_modelo_e_ignorada() {
        assert!(!eligible(&record("local", "free", false, "model")));
        assert!(!eligible(&record("local", "free", true, "")));
    }

    #[test]
    fn endpoint_exige_https_exceto_loopback() {
        assert!(safe_endpoint("https://api.example.com/v1"));
        assert!(safe_endpoint("http://localhost:11434/v1"));
        assert!(!safe_endpoint("http://api.example.com/v1"));
        assert!(!safe_endpoint("https://user:pass@example.com/v1"));
    }
}
