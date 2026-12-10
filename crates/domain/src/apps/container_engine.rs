use std::str::FromStr;

use async_trait::async_trait;

use super::{AppContainer, ComposeProject, ContainerStats, LogLines, LogQuery};
use crate::DomainError;

/// What to do with every container of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerAction {
    Start,
    Stop,
    Restart,
}

impl FromStr for ContainerAction {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "start" => Ok(Self::Start),
            "stop" => Ok(Self::Stop),
            "restart" => Ok(Self::Restart),
            other => Err(DomainError::Invalid(format!(
                "action must be start, stop or restart, got {other:?}"
            ))),
        }
    }
}

/// Resource use of one container of a project.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerUsage {
    pub name: String,
    pub service: Option<String>,
    pub stats: ContainerStats,
}

/// Port: the container runtime (Docker). Answers `Unavailable("docker")` when
/// the daemon cannot be reached.
#[async_trait]
pub trait ContainerEngine: Send + Sync {
    /// Every container on the host, running or not.
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError>;
    /// Applies `action` to every container of `project`.
    async fn control(&self, project: &ComposeProject, action: ContainerAction) -> Result<(), DomainError>;
    /// Output of all containers of `project`, merged as it arrives.
    async fn logs(&self, project: &ComposeProject, query: LogQuery) -> Result<LogLines, DomainError>;
    /// Current CPU and memory of each running container of `project`.
    async fn stats(&self, project: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_actions() {
        assert_eq!(
            "start".parse::<ContainerAction>().unwrap(),
            ContainerAction::Start
        );
        assert_eq!(
            "restart".parse::<ContainerAction>().unwrap(),
            ContainerAction::Restart
        );
        assert!("kill".parse::<ContainerAction>().is_err());
    }
}
