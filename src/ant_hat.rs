//! AntHAT: coordenação e ciclo de vida das missões pertencentes ao Grifo.
//!
//! Este módulo define regras de domínio. A persistência continua em
//! task_intelligence.rs nesta primeira etapa; a integração será posterior.

use serde::{Deserialize, Serialize};

/// AntHAT coordinates missions; Task Intelligence remains the owner of task data.

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkMode {
    Guided,
    Free,
}

impl WorkMode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "guided" => Ok(Self::Guided),
            "free" => Ok(Self::Free),
            _ => Err("Modo inválido: use guided ou free.".into()),
        }
    }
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
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "prepared" => Ok(Self::Prepared),
            "running" => Ok(Self::Running),
            "partial" => Ok(Self::Partial),
            "blocked" => Ok(Self::Blocked),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            "needs_user" => Ok(Self::NeedsUser),
            _ => Err("Estado de missão desconhecido.".into()),
        }
    }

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
        use self::MissionStatus::*;
        match self {
            Prepared => matches!(next, Running | Cancelled | NeedsUser),
            Running => matches!(next, Partial | Blocked | Completed | Failed | Cancelled | NeedsUser),
            Partial => matches!(next, Running | Blocked | Completed | Cancelled | NeedsUser),
            Blocked => matches!(next, Running | Cancelled | NeedsUser),
            Failed => matches!(next, Running | Cancelled),
            NeedsUser => matches!(next, Running | Cancelled),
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

/// Prepara uma missão sob autoridade do AntHAT; Task Intelligence persiste seus dados.
pub fn prepare_task(input: crate::task_intelligence::CreateWorkTask) -> Result<crate::task_intelligence::WorkTask, String> {
    let intent = MissionIntent {
        goal: input.goal.clone(),
        mode: WorkMode::parse(&input.mode)?,
        scope: input.scope.clone(),
        non_goals: input.non_goals.clone(),
        acceptance_criteria: input.acceptance_criteria.clone(),
        required_checks: input.required_checks.clone(),
    };
    intent.validate()?;

    let task = crate::task_intelligence::create(input)?;
    let control = MissionControl {
        task_id: task.id,
        owner: "grifo".into(),
        status: MissionStatus::parse(&task.status)?,
        intent: MissionIntent {
            goal: task.goal.clone(),
            mode: WorkMode::parse(&task.mode)?,
            scope: task.scope.clone(),
            non_goals: task.non_goals.clone(),
            acceptance_criteria: task.acceptance_criteria.clone(),
            required_checks: task.required_checks.clone(),
        },
    };
    control.validate()?;
    Ok(task)
}

/// Coordena a transição e delega a gravação atômica ao Task Intelligence.
pub fn transition_task(id: i64, next: MissionStatus, note: &str) -> Result<crate::task_intelligence::WorkTask, String> {
    let task = crate::task_intelligence::get(id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Tarefa não encontrada.".to_string())?;
    let control = MissionControl {
        task_id: task.id,
        owner: "grifo".into(),
        status: MissionStatus::parse(&task.status)?,
        intent: MissionIntent {
            goal: task.goal,
            mode: WorkMode::parse(&task.mode)?,
            scope: task.scope,
            non_goals: task.non_goals,
            acceptance_criteria: task.acceptance_criteria,
            required_checks: task.required_checks,
        },
    };
    control.validate()?;
    if !control.can_transition_to(next) {
        return Err(format!(
            "Transição de '{}' para '{}' não permitida.",
            control.status.as_str(),
            next.as_str()
        ));
    }
    crate::task_intelligence::set_status_with_source(id, next.as_str(), note, "ant_hat")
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
