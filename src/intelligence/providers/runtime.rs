//! Seleção de uma conexão cadastrada para uso real pelo chat.
//! Conexões locais aceitam loopback ou IPs privados explícitos da rede local.
//! Conexões remotas só entram quando o usuário as marcou como gratuitas.
//! Planos pagos e custos desconhecidos não são usados automaticamente.
use crate::intelligence::config::AgentConfig;
use std::collections::HashMap;
use std::net::IpAddr;

/// Aceita loopback e endereços privados literais, sem resolver nomes DNS.
/// Isso evita que um nome controlado externamente seja usado para alcançar
/// destinos internos por DNS rebinding.
fn local_host(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let host = host
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(host);
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private(),
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|v4| v4.is_loopback() || v4.is_private())
        }
        Err(_) => false,
    }
}

fn local_http(url: &reqwest::Url, allow_private_lan: bool) -> bool {
    url.scheme() == "http"
        && (url
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("localhost"))
            || (allow_private_lan && local_host(url)))
}

fn eligible(
    record: &crate::intelligence::providers::store::ProviderConnectionRecord,
    explicitly_selected: bool,
) -> bool {
    record.enabled
        && !record.model.trim().is_empty()
        && if record.kind == "local" {
            reqwest::Url::parse(&record.base_url)
                .ok()
                .is_some_and(|url| local_host(&url))
        } else {
            record.access_tier == "free" || (explicitly_selected && record.access_tier == "paid")
        }
}

fn safe_endpoint(raw: &str, allow_private_lan: bool) -> bool {
    let Ok(url) = reqwest::Url::parse(raw) else {
        return false;
    };
    (url.scheme() == "https" || local_http(&url, allow_private_lan))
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

/// Verifica a disponibilidade do endpoint antes de enviar o prompt.
/// Isso permite usar a próxima alternativa quando a conexão está fora do ar.
async fn probe(
    record: &crate::intelligence::providers::store::ProviderConnectionRecord,
    config: &AgentConfig,
) -> Result<(), String> {
    let url = format!("{}/models", config.base_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|_| "Não foi possível preparar a verificação do provedor.".to_string())?;
    let mut request = client.get(url);
    if !config.api_key.is_empty() {
        request = request.bearer_auth(&config.api_key);
        if record.provider == "anthropic" {
            request = request
                .header("x-api-key", &config.api_key)
                .header("anthropic-version", "2023-06-01");
        }
    }
    let response = request.send().await.map_err(|_| {
        format!(
            "{} está indisponível ou não respondeu ao teste.",
            record.name
        )
    })?;
    if !response.status().is_success() {
        return Err(format!(
            "{} respondeu com HTTP {}.",
            record.name,
            response.status()
        ));
    }
    Ok(())
}

/// Resolve uma conexão escolhida explicitamente por uma célula da Colmeia.
/// Não aplica fallback silencioso: a célula pediu esta IA, então indisponibilidade é erro.
pub async fn select_provider(provider_id: i64) -> Result<AgentConfig, String> {
    let records = tokio::task::spawn_blocking(
        crate::intelligence::providers::store::list_provider_connections,
    )
    .await
    .map_err(|_| "Falha ao consultar conexões cadastradas.".to_string())?
    .map_err(|_| "Falha ao consultar conexões cadastradas no SQLite.".to_string())?;
    let record = records
        .iter()
        .find(|record| record.id == provider_id)
        .ok_or_else(|| format!("A conexão de IA #{provider_id} não existe mais."))?;
    if !eligible(record, true) {
        return Err(format!(
            "{} está desabilitada ou não pode ser usada explicitamente.",
            record.name
        ));
    }
    let secrets = secrets().await?;
    let config = build_config(record, &secrets)?;
    probe(record, &config).await?;
    Ok(config)
}

/// A principal é tentada primeiro; as alternativas explícitas são testadas
/// na ordem salva. O fallback ocorre antes de iniciar a geração, nunca no meio
/// de uma resposta já transmitida ao usuário.
pub async fn select() -> Result<Option<AgentConfig>, String> {
    let selection = tokio::task::spawn_blocking(crate::intelligence::orchestrator::load)
        .await
        .map_err(|_| "Falha ao consultar a seleção global de IAs.".to_string())?
        .map_err(|_| "Falha ao consultar a seleção global no SQLite.".to_string())?;
    let records = tokio::task::spawn_blocking(
        crate::intelligence::providers::store::list_provider_connections,
    )
    .await
    .map_err(|_| "Falha ao consultar conexões cadastradas.".to_string())?
    .map_err(|_| "Falha ao consultar conexões cadastradas no SQLite.".to_string())?;
    let secrets = secrets().await?;

    let mut ordered_ids = Vec::new();
    if let Some(primary_id) = selection.primary_id {
        ordered_ids.push(primary_id);
    }
    for id in &selection.alternative_ids {
        if !ordered_ids.contains(id) {
            ordered_ids.push(*id);
        }
    }

    if !ordered_ids.is_empty() {
        let mut failures = Vec::new();
        for (position, id) in ordered_ids.iter().enumerate() {
            let Some(record) = records.iter().find(|record| record.id == *id) else {
                failures.push(format!("Conexão #{id} não existe mais."));
                continue;
            };
            if !eligible(record, true) {
                failures.push(format!(
                    "{} está desabilitada ou não atende aos requisitos de uso.",
                    record.name
                ));
                continue;
            }
            let config = match build_config(record, &secrets) {
                Ok(config) => config,
                Err(error) => {
                    failures.push(format!("{}: {error}", record.name));
                    continue;
                }
            };
            match probe(record, &config).await {
                Ok(()) => {
                    if position > 0 {
                        eprintln!("Grifo Orquestrador: fallback ativado para {} após falha na conexão anterior.", record.name);
                    }
                    return Ok(Some(config));
                }
                Err(error) => failures.push(error),
            }
        }
        return Err(format!(
            "Nenhuma IA selecionada está disponível. {}",
            failures.join(" ")
        ));
    }

    // Sem seleção global, mantém o comportamento legado por prioridade,
    // agora evitando escolher uma conexão que já esteja indisponível.
    for record in records.iter().filter(|record| eligible(record, false)) {
        if let Ok(config) = build_config(record, &secrets) {
            if probe(record, &config).await.is_ok() {
                return Ok(Some(config));
            }
        }
    }
    Ok(None)
}

fn build_config(
    record: &crate::intelligence::providers::store::ProviderConnectionRecord,
    secrets: &HashMap<String, String>,
) -> Result<AgentConfig, String> {
    let is_local = record.kind == "local";
    if !safe_endpoint(&record.base_url, is_local) {
        return Err("O endereço da IA principal não passou pela validação de segurança.".into());
    }
    let key = secrets.get(&record.secret_ref).cloned().unwrap_or_default();
    if record.kind != "local" && key.is_empty() {
        return Err("A IA principal precisa de uma credencial cadastrada.".into());
    }
    let parsed = reqwest::Url::parse(&record.base_url).ok();
    if !key.is_empty()
        && parsed
            .as_ref()
            .is_some_and(|url| !url.scheme().eq("https") && !local_http(url, is_local))
    {
        return Err("A credencial só pode ser usada com HTTPS ou loopback.".into());
    }
    Ok(AgentConfig {
        provider: record.provider.clone(),
        base_url: record.base_url.clone(),
        api_key: key,
        model: record.model.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(
        kind: &str,
        tier: &str,
        enabled: bool,
        model: &str,
        base_url: &str,
    ) -> crate::intelligence::providers::store::ProviderConnectionRecord {
        crate::intelligence::providers::store::ProviderConnectionRecord {
            id: 1,
            name: "teste".into(),
            provider: "ollama".into(),
            kind: kind.into(),
            base_url: base_url.into(),
            model: model.into(),
            access_tier: tier.into(),
            enabled,
            priority: 0,
            secret_ref: String::new(),
        }
    }

    #[test]
    fn conexao_local_elegivel_mesmo_com_custo_desconhecido() {
        assert!(eligible(
            &record(
                "local",
                "unknown",
                true,
                "qwen2.5:1.5b",
                "http://localhost:11434/v1"
            ),
            false
        ));
    }

    #[test]
    fn conexao_local_nao_pode_apontar_para_servidor_remoto() {
        assert!(!eligible(
            &record("local", "free", true, "model", "https://api.example.com/v1"),
            false
        ));
        assert!(!eligible(
            &record(
                "local",
                "free",
                true,
                "model",
                "http://api.example.com:11434/v1"
            ),
            false
        ));
    }

    #[test]
    fn remoto_pago_ou_desconhecido_nao_e_automatico() {
        assert!(!eligible(
            &record(
                "direct",
                "paid",
                true,
                "model",
                "https://api.example.com/v1"
            ),
            false
        ));
        assert!(!eligible(
            &record(
                "direct",
                "unknown",
                true,
                "model",
                "https://api.example.com/v1"
            ),
            false
        ));
        assert!(eligible(
            &record(
                "direct",
                "free",
                true,
                "model",
                "https://api.example.com/v1"
            ),
            false
        ));
    }

    #[test]
    fn conexao_paga_so_elegivel_quando_escolhida_explicitamente() {
        let paga = record(
            "direct",
            "paid",
            true,
            "model",
            "https://api.example.com/v1",
        );
        assert!(!eligible(&paga, false));
        assert!(eligible(&paga, true));

        let desconhecida = record(
            "direct",
            "unknown",
            true,
            "model",
            "https://api.example.com/v1",
        );
        assert!(!eligible(&desconhecida, true));
    }

    #[test]
    fn conexao_desabilitada_ou_sem_modelo_e_ignorada() {
        assert!(!eligible(
            &record("local", "free", false, "model", "http://localhost:11434/v1"),
            false
        ));
        assert!(!eligible(
            &record("local", "free", true, "", "http://localhost:11434/v1"),
            false
        ));
    }

    #[test]
    fn endpoint_exige_https_exceto_loopback_ou_rede_privada_local() {
        assert!(safe_endpoint("https://api.example.com/v1", false));
        assert!(safe_endpoint("http://localhost:11434/v1", true));
        assert!(safe_endpoint("http://192.168.0.134:8080/v1", true));
        assert!(safe_endpoint("http://10.0.0.8:8080/v1", true));
        assert!(safe_endpoint("http://[fd12::1]:8080/v1", true));
        assert!(!safe_endpoint("http://192.168.0.134:8080/v1", false));
        assert!(!safe_endpoint("http://api.example.com/v1", true));
        assert!(!safe_endpoint("http://8.8.8.8:8080/v1", true));
        assert!(!safe_endpoint("http://169.254.1.2:8080/v1", true));
        assert!(!safe_endpoint("https://user:pass@example.com/v1", false));
    }

    #[test]
    fn conexao_local_aceita_ip_privado_da_lan_e_recusa_ip_publico() {
        assert!(eligible(
            &record(
                "local",
                "unknown",
                true,
                "model",
                "http://192.168.0.134:8080/v1",
            ),
            false
        ));
        assert!(!eligible(
            &record("local", "unknown", true, "model", "http://8.8.8.8:8080/v1"),
            false
        ));
        assert!(!eligible(
            &record(
                "local",
                "unknown",
                true,
                "model",
                "http://servidor.local:8080/v1"
            ),
            false
        ));
    }
}
