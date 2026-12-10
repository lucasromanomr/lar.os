use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, ContainerAction, ContainerEngine};

/// Use case: start, stop or restart every container of an installed app.
#[derive(Clone)]
pub struct ControlApp {
    repo: Arc<dyn AppRepository>,
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for ControlApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControlApp").finish_non_exhaustive()
    }
}

impl ControlApp {
    pub fn new(repo: Arc<dyn AppRepository>, engine: Arc<dyn ContainerEngine>) -> Self {
        Self { repo, engine }
    }

    pub async fn execute(&self, id: &AppId, action: ContainerAction) -> Result<(), DomainError> {
        super::require(self.repo.as_ref(), id).await?;
        self.engine.control(&id.project(), action).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{Engine, Repo, app};
    use super::*;

    #[tokio::test]
    async fn controls_known_apps_only() {
        let engine = Arc::new(Engine {
            containers: Some(vec![]),
            ..Default::default()
        });
        let control = ControlApp::new(Arc::new(Repo(vec![app("blog")])), engine.clone());
        control
            .execute(&AppId::parse("blog").unwrap(), ContainerAction::Restart)
            .await
            .unwrap();
        assert_eq!(*engine.calls.lock().unwrap(), ["Restart lar-blog"]);

        let err = control
            .execute(&AppId::parse("nope").unwrap(), ContainerAction::Stop)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}
