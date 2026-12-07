//! Seleção de uma conexão cadastrada para uso real pelo chat.
//! A política inicial é conservadora: conexões locais só são elegíveis quando
//! apontam para loopback; conexões remotas só entram quando o usuário as
//! marcou explicitamente como gratuitas. Planos pagos e custos desconhecidos
//! não são usados automaticamente.
use crate::{config::AgentConfig, database};
use std::collections::HashMap;

fn loopback_host(url: &reqwest::Url) -> bool {
    matches!(url.host_str(), Some("localhost") | Some("127.0.0.1") | Some("::1"))
}

fn local_http(url: &reqwest::Url) -> bool {
    url.scheme() == "http" && loopback_host(url)
}

fn eligible(record: &database::ProviderConnectionRecord, explicitly_selected: bool) -> bool {
    record.enabled
        && !record.model.trim().is_empty()
        && if record.kind == "local" {
            reqwest::Url::parse(&record.base_url)
                .ok()
                .is_some_and(|url| loopback_host(&url))
        } else {
            record.access_tier == "free" || (explicitly_selected && record.access_tier == "paid")
        }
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

/// A IA principal escolhida pelo usuário tem precedência absoluta.
/// Sem seleção explícita, preserva o roteamento legado por prioridade.
pub async fn select(legacy: &AgentConfig) -> Result<Option<AgentConfig>, String> {
    let selection = tokio::task::spawn_blocking(crate::orchestration::load)
        .await
        .map_err(|_| "Falha ao consultar a seleção global de IAs.".to_string())?
        .map_err(|_| "Falha ao consultar a seleção global no SQLite.".to_string())?;
    let records = tokio::task::spawn_blocking(database::list_provider_connections)
        .await
        .map_err(|_| "Falha ao consultar conexões cadastradas.".to_string())?
        .map_err(|_| "Falha ao consultar conexões cadastradas no SQLite.".to_string())?;
    let secrets = secrets().await?;

    if let Some(primary_id) = selection.primary_id {
        let record = records.iter().find(|record| record.id == primary_id)
            .ok_or_else(|| "A IA principal configurada não existe mais. Revise a Orquestração.".to_string())?;
        if !eligible(record, true) {
            return Err("A IA principal está desabilitada ou não atende aos requisitos mínimos. Revise a Orquestração.".to_string());
        }
        return build_config(record, &secrets, legacy).map(Some);
    }

    for record in records.iter().filter(|record| eligible(record, false)) {
        if let Ok(config) = build_config(record, &secrets, legacy) {
            return Ok(Some(config));
        }
    }
    Ok(None)
}

fn build_config(
    record: &database::ProviderConnectionRecord,
    secrets: &HashMap<String, String>,
    legacy: &AgentConfig,
) -> Result<AgentConfig, String> {
    if !safe_endpoint(&record.base_url) {
        return Err("O endereço da IA principal não passou pela validação de segurança.".into());
    }
    let key = secrets.get(&record.secret_ref).cloned().unwrap_or_default();
    if record.kind != "local" && key.is_empty() {
        return Err("A IA principal precisa de uma credencial cadastrada.".into());
    }
    let parsed = reqwest::Url::parse(&record.base_url).ok();
    if !key.is_empty() && parsed.as_ref().is_some_and(|url| !url.scheme().eq("https") && !local_http(url)) {
        return Err("A credencial só pode ser usada com HTTPS ou loopback.".into());
    }
    Ok(AgentConfig {
        provider: record.provider.clone(),
        base_url: record.base_url.clone(),
        api_key: key,
        model: record.model.clone(),
        agent_folder: legacy.agent_folder.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: &str, tier: &str, enabled: bool, model: &str, base_url: &str) -> database::ProviderConnectionRecord {
        database::ProviderConnectionRecord {
            id: 1, name: "teste".into(), provider: "ollama".into(), kind: kind.into(),
            base_url: base_url.into(), model: model.into(),
            access_tier: tier.into(), enabled, priority: 0, secret_ref: String::new(),
        }
    }

    #[test]
    fn conexao_local_elegivel_mesmo_com_custo_desconhecido() {
        assert!(eligible(&record("local", "unknown", true, "qwen2.5:1.5b", "http://localhost:11434/v1"), false));
    }

    #[test]
    fn conexao_local_nao_pode_apontar_para_servidor_remoto() {
        assert!(!eligible(&record("local", "free", true, "model", "https://api.example.com/v1"), false));
        assert!(!eligible(&record("local", "free", true, "model", "http://192.168.1.20:11434/v1"), false));
    }

    #[test]
    fn remoto_pago_ou_desconhecido_nao_e_automatico() {
        assert!(!eligible(&record("direct", "paid", true, "model", "https://api.example.com/v1"), false));
        assert!(!eligible(&record("direct", "unknown", true, "model", "https://api.example.com/v1"), false));
        assert!(eligible(&record("direct", "free", true, "model", "https://api.example.com/v1"), false));
    }

    #[test]
    fn conexao_desabilitada_ou_sem_modelo_e_ignorada() {
        assert!(!eligible(&record("local", "free", false, "model", "http://localhost:11434/v1"), false));
        assert!(!eligible(&record("local", "free", true, "", "http://localhost:11434/v1"), false));
    }

    #[test]
    fn endpoint_exige_https_exceto_loopback() {
        assert!(safe_endpoint("https://api.example.com/v1"));
        assert!(safe_endpoint("http://localhost:11434/v1"));
        assert!(!safe_endpoint("http://api.example.com/v1"));
        assert!(!safe_endpoint("https://user:pass@example.com/v1"));
    }
}
