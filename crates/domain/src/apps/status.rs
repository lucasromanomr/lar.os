use super::{AppContainer, ContainerState};

/// State of an app as a whole, folded from its containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStatus {
    /// Every container runs.
    Running,
    /// Containers exist and none runs.
    Stopped,
    /// At least one container is restarting (often a crash loop).
    Restarting,
    /// Some containers run and some do not.
    Partial,
    /// The app is recorded but Docker has no container for it.
    Missing,
    /// Docker could not be asked.
    Unknown,
}

impl AppStatus {
    pub fn of(containers: &[AppContainer]) -> Self {
        if containers.is_empty() {
            return Self::Missing;
        }
        if containers.iter().any(|c| c.state == ContainerState::Restarting) {
            return Self::Restarting;
        }
        match containers.iter().filter(|c| c.state.is_running()).count() {
            0 => Self::Stopped,
            n if n == containers.len() => Self::Running,
            _ => Self::Partial,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(states: &[ContainerState]) -> Vec<AppContainer> {
        states
            .iter()
            .map(|&state| AppContainer {
                id: String::new(),
                name: String::new(),
                project: None,
                service: None,
                image: String::new(),
                state,
                status: String::new(),
                ports: vec![],
            })
            .collect()
    }

    #[test]
    fn folds_container_states() {
        use ContainerState::*;
        assert_eq!(AppStatus::of(&[]), AppStatus::Missing);
        assert_eq!(AppStatus::of(&with(&[Running, Running])), AppStatus::Running);
        assert_eq!(AppStatus::of(&with(&[Exited, Created])), AppStatus::Stopped);
        assert_eq!(AppStatus::of(&with(&[Running, Exited])), AppStatus::Partial);
        assert_eq!(
            AppStatus::of(&with(&[Running, Restarting])),
            AppStatus::Restarting
        );
    }
}
