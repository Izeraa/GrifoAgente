//! Tipos e seleção determinística de modelos para a futura orquestração multi-provedor.
//!
//! Este módulo não faz chamadas de rede nem lê segredos. Ele recebe metadados já
//! conhecidos e produz uma lista ordenada de candidatos com justificativas.
//! Capacidades desconhecidas nunca são tratadas como capacidades confirmadas.
pub mod catalog;
pub mod runtime;
pub mod store;


use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Direct,
    Aggregator,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessTier {
    Free,
    Paid,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Healthy,
    Degraded,
    Unknown,
    Unavailable,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCapabilities {
    pub streaming: Option<bool>,
    pub tool_calling: Option<bool>,
    pub vision: Option<bool>,
    pub structured_json: Option<bool>,
    pub context_window: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCandidate {
    pub provider_id: String,
    pub provider_name: String,
    pub provider_kind: ProviderKind,
    pub model_id: String,
    pub access_tier: AccessTier,
    pub enabled: bool,
    pub health: Health,
    pub priority: i32,
    pub latency_ms: Option<u64>,
    pub capabilities: ModelCapabilities,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRequirements {
    pub streaming: bool,
    pub tool_calling: bool,
    pub vision: bool,
    pub structured_json: bool,
    pub min_context_window: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingPolicy {
    pub free_first: bool,
    pub allow_paid: bool,
    pub allow_unknown_cost: bool,
    pub skip_unhealthy: bool,
}

impl Default for RoutingPolicy {
    fn default() -> Self {
        Self {
            free_first: true,
            allow_paid: false,
            allow_unknown_cost: false,
            skip_unhealthy: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedCandidate {
    pub candidate: ModelCandidate,
    pub reasons: Vec<String>,
}

fn capability_matches(required: bool, available: Option<bool>) -> bool {
    !required || available == Some(true)
}

fn meets_requirements(model: &ModelCandidate, requirements: &TaskRequirements) -> bool {
    capability_matches(requirements.streaming, model.capabilities.streaming)
        && capability_matches(requirements.tool_calling, model.capabilities.tool_calling)
        && capability_matches(requirements.vision, model.capabilities.vision)
        && capability_matches(
            requirements.structured_json,
            model.capabilities.structured_json,
        )
        && requirements.min_context_window.map_or(true, |minimum| {
            model
                .capabilities
                .context_window
                .is_some_and(|size| size >= minimum)
        })
}

/// Filtra e ordena candidatos sem realizar I/O.
///
/// A ordenação é determinística: tier de acesso, saúde, prioridade configurada,
/// latência conhecida e identificadores estáveis. Custo desconhecido não é
/// presumido gratuito.
pub fn rank_candidates(
    candidates: &[ModelCandidate],
    requirements: &TaskRequirements,
    policy: &RoutingPolicy,
) -> Vec<RankedCandidate> {
    let mut ranked: Vec<RankedCandidate> = candidates
        .iter()
        .filter_map(|candidate| {
            if !candidate.enabled {
                return None;
            }
            if candidate.health == Health::Unavailable
                || (policy.skip_unhealthy && candidate.health == Health::Degraded)
            {
                return None;
            }
            match candidate.access_tier {
                AccessTier::Paid if !policy.allow_paid => return None,
                AccessTier::Unknown if !policy.allow_unknown_cost => return None,
                _ => {}
            }
            if !meets_requirements(candidate, requirements) {
                return None;
            }

            let mut reasons = Vec::new();
            match candidate.access_tier {
                AccessTier::Free => reasons.push("acesso marcado como gratuito".to_string()),
                AccessTier::Paid => reasons.push("acesso pago permitido pela política".to_string()),
                AccessTier::Unknown => {
                    reasons.push("custo desconhecido permitido explicitamente".to_string())
                }
            }
            match candidate.health {
                Health::Healthy => reasons.push("provedor saudável".to_string()),
                Health::Unknown => reasons.push("saúde ainda não verificada".to_string()),
                Health::Degraded => reasons.push("provedor degradado, mas elegível".to_string()),
                Health::Unavailable => return None,
            }
            if candidate.priority != 0 {
                reasons.push(format!("prioridade configurada: {}", candidate.priority));
            }
            Some(RankedCandidate {
                candidate: candidate.clone(),
                reasons,
            })
        })
        .collect();

    ranked.sort_by(|a, b| {
        let tier_rank = |tier: AccessTier| match tier {
            AccessTier::Free => 0,
            AccessTier::Paid => 1,
            AccessTier::Unknown => 2,
        };
        let health_rank = |health: Health| match health {
            Health::Healthy => 0,
            Health::Unknown => 1,
            Health::Degraded => 2,
            Health::Unavailable => 3,
        };
        let a_latency = a.candidate.latency_ms.unwrap_or(u64::MAX);
        let b_latency = b.candidate.latency_ms.unwrap_or(u64::MAX);
        let tier_order = if policy.free_first {
            tier_rank(a.candidate.access_tier).cmp(&tier_rank(b.candidate.access_tier))
        } else {
            std::cmp::Ordering::Equal
        };
        tier_order
            .then_with(|| health_rank(a.candidate.health).cmp(&health_rank(b.candidate.health)))
            .then_with(|| b.candidate.priority.cmp(&a.candidate.priority))
            .then_with(|| a_latency.cmp(&b_latency))
            .then_with(|| a.candidate.provider_id.cmp(&b.candidate.provider_id))
            .then_with(|| a.candidate.model_id.cmp(&b.candidate.model_id))
    });

    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(
        provider_id: &str,
        model_id: &str,
        tier: AccessTier,
        health: Health,
    ) -> ModelCandidate {
        ModelCandidate {
            provider_id: provider_id.into(),
            provider_name: provider_id.into(),
            provider_kind: ProviderKind::Direct,
            model_id: model_id.into(),
            access_tier: tier,
            enabled: true,
            health,
            priority: 0,
            latency_ms: None,
            capabilities: ModelCapabilities {
                streaming: Some(true),
                tool_calling: Some(true),
                vision: Some(false),
                structured_json: Some(true),
                context_window: Some(16_384),
            },
        }
    }

    #[test]
    fn gratuito_vem_antes_do_pago_quando_pago_e_permitido() {
        let models = vec![
            candidate("paid", "model-paid", AccessTier::Paid, Health::Healthy),
            candidate("free", "model-free", AccessTier::Free, Health::Healthy),
        ];
        let policy = RoutingPolicy {
            allow_paid: true,
            ..RoutingPolicy::default()
        };
        let ranked = rank_candidates(&models, &TaskRequirements::default(), &policy);
        assert_eq!(ranked[0].candidate.provider_id, "free");
        assert_eq!(ranked[1].candidate.provider_id, "paid");
    }

    #[test]
    fn pago_e_excluido_por_padrao() {
        let models = vec![candidate(
            "paid",
            "model",
            AccessTier::Paid,
            Health::Healthy,
        )];
        assert!(rank_candidates(
            &models,
            &TaskRequirements::default(),
            &RoutingPolicy::default()
        )
        .is_empty());
    }

    #[test]
    fn capacidade_desconhecida_nao_satisfaz_requisito() {
        let mut model = candidate("provider", "model", AccessTier::Free, Health::Healthy);
        model.capabilities.tool_calling = None;
        let requirements = TaskRequirements {
            tool_calling: true,
            ..TaskRequirements::default()
        };
        assert!(rank_candidates(&[model], &requirements, &RoutingPolicy::default()).is_empty());
    }

    #[test]
    fn modelo_desabilitado_ou_indisponivel_e_excluido() {
        let mut disabled = candidate("disabled", "model", AccessTier::Free, Health::Healthy);
        disabled.enabled = false;
        let unavailable = candidate("offline", "model", AccessTier::Free, Health::Unavailable);
        assert!(rank_candidates(
            &[disabled, unavailable],
            &TaskRequirements::default(),
            &RoutingPolicy::default()
        )
        .is_empty());
    }

    #[test]
    fn latencia_e_desempate_deterministico() {
        let mut slow = candidate("slow", "model", AccessTier::Free, Health::Healthy);
        slow.latency_ms = Some(900);
        let mut fast = candidate("fast", "model", AccessTier::Free, Health::Healthy);
        fast.latency_ms = Some(100);
        let ranked = rank_candidates(
            &[slow, fast],
            &TaskRequirements::default(),
            &RoutingPolicy::default(),
        );
        assert_eq!(ranked[0].candidate.provider_id, "fast");
    }
}
