use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ContainerAction, ContainerEngine};

/// Use case: start, stop or restart every container of an installed app.
#[derive(Clone)]
pub struct ControlApp {
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for ControlApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControlApp").finish_non_exhaustive()
    }
}

impl ControlApp {
    pub fn new(engine: Arc<dyn ContainerEngine>) -> Self {
        Self { engine }
    }

    pub async fn execute(&self, id: &str, action: ContainerAction) -> Result<(), DomainError> {
        let project = AppId::parse(id)?.project();
        let containers: Vec<_> = self
            .engine
            .list()
            .await?
            .into_iter()
            .filter(|c| c.project.as_deref() == Some(project.as_str()))
            .collect();
        if containers.is_empty() {
            return Err(DomainError::NotFound(format!("containers of app \"{id}\"")));
        }
        for c in &containers {
            self.engine.act(&c.id, action).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::ContainerState;

    use super::*;
    use crate::apps::fakes::{FakeEngine, container};

    #[tokio::test]
    async fn acts_on_every_container_of_the_app() {
        let engine = Arc::new(FakeEngine {
            containers: vec![
                container("web", Some("lar-immich"), ContainerState::Running, None),
                container("db", Some("lar-immich"), ContainerState::Running, None),
                container("other", Some("lar-gitea"), ContainerState::Running, None),
            ],
            ..FakeEngine::default()
        });
        ControlApp::new(engine.clone())
            .execute("immich", ContainerAction::Restart)
            .await
            .unwrap();
        assert_eq!(*engine.calls.lock().unwrap(), ["restart web", "restart db"]);
    }

    #[tokio::test]
    async fn unknown_app_is_not_found() {
        let err = ControlApp::new(Arc::new(FakeEngine::default()))
            .execute("nope", ContainerAction::Start)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}
