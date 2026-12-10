use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{ContainerAction, ContainerEngine, ContainerId};

/// Use case: start, stop or restart one container.
#[derive(Clone)]
pub struct ControlContainer {
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for ControlContainer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControlContainer").finish_non_exhaustive()
    }
}

impl ControlContainer {
    pub fn new(engine: Arc<dyn ContainerEngine>) -> Self {
        Self { engine }
    }

    pub async fn execute(&self, id: &str, action: ContainerAction) -> Result<(), DomainError> {
        self.engine.act(&ContainerId::parse(id)?, action).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::ContainerState;

    use super::*;
    use crate::apps::fakes::{FakeEngine, container};

    #[tokio::test]
    async fn acts_on_valid_ids_only() {
        let engine = Arc::new(FakeEngine {
            containers: vec![container("web", None, ContainerState::Running, None)],
            ..FakeEngine::default()
        });
        let control = ControlContainer::new(engine.clone());
        control.execute("web", ContainerAction::Stop).await.unwrap();
        assert_eq!(*engine.calls.lock().unwrap(), ["stop web"]);
        let bad = control.execute("../web", ContainerAction::Stop).await;
        assert!(matches!(bad, Err(DomainError::Invalid(_))));
    }
}
