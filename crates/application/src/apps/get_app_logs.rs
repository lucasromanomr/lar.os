use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, ContainerEngine, LogLines, LogQuery};

/// Use case: read (and optionally follow) the output of an installed app.
#[derive(Clone)]
pub struct GetAppLogs {
    repo: Arc<dyn AppRepository>,
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for GetAppLogs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAppLogs").finish_non_exhaustive()
    }
}

impl GetAppLogs {
    pub fn new(repo: Arc<dyn AppRepository>, engine: Arc<dyn ContainerEngine>) -> Self {
        Self { repo, engine }
    }

    pub async fn execute(&self, id: &AppId, query: LogQuery) -> Result<LogLines, DomainError> {
        super::require(self.repo.as_ref(), id).await?;
        self.engine.logs(&id.project(), query).await
    }
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;
    use lar_domain::apps::LogTail;

    use super::super::fakes::{Engine, Repo, app};
    use super::*;

    #[tokio::test]
    async fn streams_the_app_project() {
        let engine = Arc::new(Engine {
            containers: Some(vec![]),
            ..Default::default()
        });
        let logs = GetAppLogs::new(Arc::new(Repo(vec![app("blog")])), engine.clone());
        let query = LogQuery {
            tail: LogTail::new(10).unwrap(),
            follow: false,
        };
        let lines: Vec<_> = logs
            .execute(&AppId::parse("blog").unwrap(), query)
            .await
            .unwrap()
            .collect()
            .await;
        assert_eq!(lines.len(), 1);
        assert_eq!(*engine.calls.lock().unwrap(), ["logs lar-blog 10 false"]);
        let err = logs
            .execute(&AppId::parse("x").unwrap(), query)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
    }
}
