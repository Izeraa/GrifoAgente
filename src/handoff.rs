//! Contrato canônico de transferência de missão, independente do executor.
//!
//! Este módulo define o formato de domínio. Não acessa SQLite, não chama provedores
//! e não renderiza prompts. A persistência atual continua em task_intelligence.rs;
//! a integração será feita em uma etapa posterior.

use serde::{Deserialize, Serialize};

pub const HANDOFF_SCHEMA_VERSION: u32 = 1;
pub const HANDOFF_FORMAT: &str = "grifo.handoff";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceOrigin {
    Human,
    ToolObservation,
    ExecutorDeclaration,
    HistoricalRecord,
    GrifoInference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub description: String,
    pub origin: EvidenceOrigin,
    #[serde(default)]
    pub source_ref: Option<String>,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtifactReference {
    pub path: String,
    #[serde(default)]
    pub before_sha256: Option<String>,
    #[serde(default)]
    pub after_sha256: Option<String>,
    #[serde(default)]
    pub validation_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecutorIdentity {
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandoffMission {
    /// Identificador da tarefa já persistida pelo Grifo.
    pub task_id: i64,
    /// Identificador opcional da missão observada pelo Sentinela.
    #[serde(default)]
    pub mission_id: Option<i64>,
    /// O proprietário da missão é o Grifo, não o executor.
    pub owner: String,
    pub goal: String,
    pub mode: String,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default)]
    pub non_goals: Vec<String>,
    #[serde(default)]
    pub acceptance_criteria: Vec<String>,
    #[serde(default)]
    pub required_checks: Vec<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandoffSnapshot {
    pub format: String,
    pub schema_version: u32,
    pub task: HandoffMission,
    pub created_at: String,
    #[serde(default)]
    pub previous_executor: Option<ExecutorIdentity>,
    #[serde(default)]
    pub progress_summary: String,
    #[serde(default)]
    pub completed_items: Vec<String>,
    #[serde(default)]
    pub pending_items: Vec<String>,
    #[serde(default)]
    pub blockers: Vec<String>,
    #[serde(default)]
    pub evidence: Vec<EvidenceRecord>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactReference>,
    #[serde(default)]
    pub context_refs: Vec<String>,
}

impl HandoffSnapshot {
    /// Valida invariantes mínimas antes de persistir ou transferir o snapshot.
    pub fn validate(&self) -> Result<(), String> {
        if self.format != HANDOFF_FORMAT {
            return Err("Formato de Handoff desconhecido.".into());
        }
        if self.schema_version != HANDOFF_SCHEMA_VERSION {
            return Err(format!(
                "Versão de schema incompatível: {} (esperada {}).",
                self.schema_version, HANDOFF_SCHEMA_VERSION
            ));
        }
        if self.task.task_id <= 0 {
            return Err("task_id deve ser positivo.".into());
        }
        if self.task.owner.trim() != "grifo" {
            return Err("A missão deve permanecer sob propriedade do Grifo.".into());
        }
        if self.task.goal.trim().is_empty() {
            return Err("O objetivo da missão não pode ficar vazio.".into());
        }
        if self.created_at.trim().is_empty() {
            return Err("created_at é obrigatório.".into());
        }
        if self.task.scope.len() > 128
            || self.task.non_goals.len() > 128
            || self.task.acceptance_criteria.len() > 128
            || self.task.required_checks.len() > 128
            || self.evidence.len() > 512
            || self.artifacts.len() > 512
            || self.context_refs.len() > 512
        {
            return Err("O snapshot excede os limites de coleções.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> HandoffSnapshot {
        HandoffSnapshot {
            format: HANDOFF_FORMAT.into(),
            schema_version: HANDOFF_SCHEMA_VERSION,
            task: HandoffMission {
                task_id: 7,
                mission_id: None,
                owner: "grifo".into(),
                goal: "Separar os módulos".into(),
                mode: "guided".into(),
                scope: vec![],
                non_goals: vec![],
                acceptance_criteria: vec![],
                required_checks: vec![],
                status: "prepared".into(),
            },
            created_at: "2026-12-09T00:00:00Z".into(),
            previous_executor: None,
            progress_summary: String::new(),
            completed_items: vec![],
            pending_items: vec![],
            blockers: vec![],
            evidence: vec![],
            artifacts: vec![],
            context_refs: vec![],
        }
    }

    #[test]
    fn accepts_valid_grifo_owned_snapshot() {
        assert!(sample().validate().is_ok());
    }

    #[test]
    fn rejects_snapshot_owned_by_executor() {
        let mut snapshot = sample();
        snapshot.task.owner = "qwen".into();
        assert!(snapshot.validate().is_err());
    }

    #[test]
    fn rejects_unknown_schema_version() {
        let mut snapshot = sample();
        snapshot.schema_version += 1;
        assert!(snapshot.validate().is_err());
    }
}
