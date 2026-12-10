use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{ContainerEngine, ContainerId, LogStream};

use super::check_tail;

/// Use case: the last lines a container wrote, then each new one as it comes.
#[derive(Clone)]
pub struct FollowContainerLogs {
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for FollowContainerLogs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FollowContainerLogs").finish_non_exhaustive()
    }
}

impl FollowContainerLogs {
    pub fn new(engine: Arc<dyn ContainerEngine>) -> Self {
        Self { engine }
    }

    pub async fn execute(&self, id: &str, tail: usize) -> Result<LogStream, DomainError> {
        check_tail(tail)?;
        self.engine.follow_logs(&ContainerId::parse(id)?, tail).await
    }
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;

    use super::*;
    use crate::apps::fakes::FakeEngine;

    #[tokio::test]
    async fn streams_lines() {
        let follow = FollowContainerLogs::new(Arc::new(FakeEngine::default()));
        let lines: Vec<_> = follow.execute("web", 3).await.unwrap().collect().await;
        assert_eq!(lines.len(), 3);
        assert!(follow.execute("web", 0).await.is_err());
    }
}
