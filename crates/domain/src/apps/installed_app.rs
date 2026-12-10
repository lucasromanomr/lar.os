use super::{AppId, Container, ContainerState};

/// What Lar keeps about an app it installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRecord {
    pub id: AppId,
    pub name: String,
    pub icon: String,
    pub web_port: Option<u16>,
    pub web_path: String,
    pub version: String,
    pub status: InstallStatus,
}

/// Progress of the last install or update of an app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallStatus {
    /// Downloading images.
    Pulling,
    /// Creating and starting containers.
    Starting,
    Ready,
    /// The reason, in words the user can read.
    Failed(String),
}

impl InstallStatus {
    /// True while a background task is still working on the app.
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Pulling | Self::Starting)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pulling => "pulling",
            Self::Starting => "starting",
            Self::Ready => "ready",
            Self::Failed(_) => "failed",
        }
    }
}

/// Whether an app's containers are up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Running,
    /// Some containers run, others do not.
    Partial,
    Stopped,
    /// No containers (not created yet, or removed by hand).
    Missing,
}

impl RunState {
    pub fn of(containers: &[Container]) -> Self {
        let running = containers
            .iter()
            .filter(|c| c.state == ContainerState::Running)
            .count();
        match running {
            _ if containers.is_empty() => Self::Missing,
            0 => Self::Stopped,
            n if n == containers.len() => Self::Running,
            _ => Self::Partial,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Partial => "partial",
            Self::Stopped => "stopped",
            Self::Missing => "missing",
        }
    }
}

/// An installed app with its containers and their live usage.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledApp {
    pub record: AppRecord,
    pub state: RunState,
    pub containers: Vec<Container>,
    /// Sum over the app's running containers, 0 to 100.
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::ContainerId;

    fn c(state: ContainerState) -> Container {
        Container {
            id: ContainerId::parse("c").unwrap(),
            name: "c".into(),
            image: "i".into(),
            state,
            status: String::new(),
            project: None,
            service: None,
            ports: vec![],
            created: 0,
        }
    }

    #[test]
    fn run_state_summarises_containers() {
        use ContainerState::{Exited, Running};
        assert_eq!(RunState::of(&[]), RunState::Missing);
        assert_eq!(RunState::of(&[c(Exited)]), RunState::Stopped);
        assert_eq!(RunState::of(&[c(Running), c(Running)]), RunState::Running);
        assert_eq!(RunState::of(&[c(Running), c(Exited)]), RunState::Partial);
    }
}
