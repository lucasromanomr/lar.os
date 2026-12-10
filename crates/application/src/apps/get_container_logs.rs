use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{ContainerEngine, ContainerId};

use super::check_tail;

/// Use case: the last lines a container wrote.
#[derive(Clone)]
pub struct GetContainerLogs {
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for GetContainerLogs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetContainerLogs").finish_non_exhaustive()
    }
}

impl GetContainerLogs {
    pub const DEFAULT_TAIL: usize = 200;

    pub fn new(engine: Arc<dyn ContainerEngine>) -> Self {
        Self { engine }
    }

    pub async fn execute(&self, id: &str, tail: usize) -> Result<Vec<String>, DomainError> {
        check_tail(tail)?;
        self.engine.logs(&ContainerId::parse(id)?, tail).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::fakes::FakeEngine;

    #[tokio::test]
    async fn returns_the_tail_and_checks_bounds() {
        let logs = GetContainerLogs::new(Arc::new(FakeEngine::default()));
        assert_eq!(
            logs.execute("web", 2).await.unwrap(),
            ["web line 0", "web line 1"]
        );
        assert!(matches!(
            logs.execute("web", 0).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            logs.execute("a/b", 5).await,
            Err(DomainError::Invalid(_))
        ));
    }
}
