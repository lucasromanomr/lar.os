use std::sync::Arc;

use futures_util::{StreamExt, future};
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, ContainerEngine, LogLines, LogQuery, LogTail};

/// Use case: the last lines of an app's output for a download, from one
/// service or all of them.
#[derive(Clone)]
pub struct DownloadAppLogs {
    repo: Arc<dyn AppRepository>,
    engine: Arc<dyn ContainerEngine>,
}

impl std::fmt::Debug for DownloadAppLogs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadAppLogs").finish_non_exhaustive()
    }
}

impl DownloadAppLogs {
    pub fn new(repo: Arc<dyn AppRepository>, engine: Arc<dyn ContainerEngine>) -> Self {
        Self { repo, engine }
    }

    /// The last `tail` lines of every container; with `service`, only that
    /// service's lines among them (so possibly fewer than `tail`).
    pub async fn execute(
        &self,
        id: &AppId,
        service: Option<String>,
        tail: LogTail,
    ) -> Result<LogLines, DomainError> {
        super::require(self.repo.as_ref(), id).await?;
        let lines = self
            .engine
            .logs(&id.project(), LogQuery { tail, follow: false })
            .await?;
        Ok(match service {
            None => lines,
            Some(service) => LogLines::new(
                lines.filter(move |line| future::ready(line.as_ref().map_or(true, |l| l.service == service))),
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use futures_util::TryStreamExt;

    use super::super::fakes::{Engine, Repo, app};
    use super::*;

    #[tokio::test]
    async fn filters_by_service_with_a_long_tail() {
        let engine = Arc::new(Engine {
            containers: Some(vec![]),
            ..Default::default()
        });
        let logs = DownloadAppLogs::new(Arc::new(Repo(vec![app("blog")])), engine.clone());
        let id = AppId::parse("blog").unwrap();
        let all: Vec<_> = logs
            .execute(&id, None, LogTail::DOWNLOAD_DEFAULT)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert_eq!(all.len(), 1);
        let none: Vec<_> = logs
            .execute(&id, Some("db".into()), LogTail::DOWNLOAD_DEFAULT)
            .await
            .unwrap()
            .try_collect()
            .await
            .unwrap();
        assert!(none.is_empty());
        assert_eq!(engine.calls.lock().unwrap()[0], "logs lar-blog 10000 false");
        let missing = logs
            .execute(&AppId::parse("x").unwrap(), None, LogTail::DOWNLOAD_DEFAULT)
            .await;
        assert!(matches!(missing, Err(DomainError::NotFound(_))));
    }
}
