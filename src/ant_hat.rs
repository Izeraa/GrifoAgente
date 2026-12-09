//! AntHAT: coordenação e ciclo de vida das missões pertencentes ao Grifo.
//!
//! Este módulo define regras de domínio. A persistência continua em
//! task_intelligence.rs nesta primeira etapa; a integração será posterior.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkMode {
    Guided,
    Free,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MissionStatus {
    Prepared,
    Running,
    Partial,
    Blocked,
    Completed,
    Failed,
    Cancelled,
    NeedsUser,
}

impl MissionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Prepared => "prepared",
            Self::Running => "running",
            Self::Partial => "partial",
            Self::Blocked => "blocked",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::NeedsUser => "needs_user",
        }
    }

    pub fn allows(self, next: Self) -> bool {
        use MissionStatus::*;
        if self == next {
            return true;
        }
        match self {
            Prepared => matches!(next, Running | Blocked | Cancelled | NeedsUser),
            Running => matches!(next, Partial | Blocked | Completed | Failed | Cancelled | NeedsUser),
            Partial => matches!(next, Running | Blocked | Cancelled | NeedsUser),
            Blocked => matches!(next, Prepared | Running | Cancelled | NeedsUser),
            Failed => matches!(next, Running | Cancelled | NeedsUser),
            NeedsUser => matches!(next, Prepared | Running | Blocked | Cancelled),
            Completed | Cancelled => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissionIntent {
    pub goal: String,
    pub mode: WorkMode,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default)]
    pub non_goals: Vec<String>,
    #[serde(default)]
    pub acceptance_criteria: Vec<String>,
    #[serde(default)]
    pub required_checks: Vec<String>,
}

impl MissionIntent {
    pub fn validate(&self) -> Result<(), String> {
        if self.goal.trim().is_empty() {
            return Err("A missão precisa de um objetivo.".into());
        }
        if self.goal.len() > 16 * 1024 {
            return Err("O objetivo excede 16 KiB.".into());
        }
        for (name, values) in [
            ("scope", &self.scope),
            ("non_goals", &self.non_goals),
            ("acceptance_criteria", &self.acceptance_criteria),
            ("required_checks", &self.required_checks),
        ] {
            if values.len() > 128 {
                return Err(format!("A lista {name} excede 128 itens."));
            }
            if values.iter().any(|value| value.len() > 4096) {
                return Err(format!("Um item da lista {name} excede 4 KiB."));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissionControl {
    pub task_id: i64,
    /// Propriedade fixa do Grifo; executor é apenas um participante temporário.
    pub owner: String,
    pub status: MissionStatus,
    pub intent: MissionIntent,
}

impl MissionControl {
    pub fn validate(&self) -> Result<(), String> {
        if self.task_id <= 0 {
            return Err("task_id deve ser positivo.".into());
        }
        if self.owner != "grifo" {
            return Err("A missão deve pertencer ao Grifo.".into());
        }
        self.intent.validate()
    }

    pub fn can_transition_to(&self, next: MissionStatus) -> bool {
        self.status.allows(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mission(status: MissionStatus) -> MissionControl {
        MissionControl {
            task_id: 1,
            owner: "grifo".into(),
            status,
            intent: MissionIntent {
                goal: "Construir os módulos".into(),
                mode: WorkMode::Guided,
                scope: vec![],
                non_goals: vec![],
                acceptance_criteria: vec![],
                required_checks: vec![],
            },
        }
    }

    #[test]
    fn mission_remains_owned_by_grifo() {
        assert!(mission(MissionStatus::Prepared).validate().is_ok());
        let mut other = mission(MissionStatus::Prepared);
        other.owner = "executor".into();
        assert!(other.validate().is_err());
    }

    #[test]
    fn completed_mission_cannot_be_reopened_by_normal_transition() {
        assert!(!MissionStatus::Completed.allows(MissionStatus::Running));
    }

    #[test]
    fn partial_mission_can_resume() {
        assert!(MissionStatus::Partial.allows(MissionStatus::Running));
    }
}
