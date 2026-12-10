use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRecord, AppRepository};

/// Use case: how the last install or update of an app is going.
#[derive(Clone)]
pub struct GetInstallStatus {
    repo: Arc<dyn AppRepository>,
}

impl std::fmt::Debug for GetInstallStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetInstallStatus").finish_non_exhaustive()
    }
}

impl GetInstallStatus {
    pub fn new(repo: Arc<dyn AppRepository>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, id: &str) -> Result<AppRecord, DomainError> {
        self.repo
            .get(&AppId::parse(id)?)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("app \"{id}\"")))
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::InstallStatus;

    use super::*;
    use crate::apps::fakes::{FakeRepo, record_for};

    #[tokio::test]
    async fn reads_the_record() {
        let repo = FakeRepo::with([record_for("gitea", InstallStatus::Starting)]);
        let get = GetInstallStatus::new(Arc::new(repo));
        assert_eq!(
            get.execute("gitea").await.unwrap().status,
            InstallStatus::Starting
        );
        assert!(matches!(get.execute("nope").await, Err(DomainError::NotFound(_))));
    }
}
