//! Administrative access group operations.
use lar_domain::DomainError;
use lar_domain::app_access::{AccessGroup, GroupStore};
use std::sync::Arc;

/// Lists groups and validates replacements before atomically changing access.
#[derive(Clone)]
pub struct ManageGroups(Arc<dyn GroupStore>);

impl std::fmt::Debug for ManageGroups {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManageGroups").finish_non_exhaustive()
    }
}

impl ManageGroups {
    pub fn new(store: Arc<dyn GroupStore>) -> Self {
        Self(store)
    }

    pub async fn list(&self) -> Result<Vec<AccessGroup>, DomainError> {
        self.0.list().await
    }

    pub async fn save(
        &self,
        id: Option<i64>,
        revision: i64,
        name: &str,
        users: &[i64],
        apps: &[String],
    ) -> Result<AccessGroup, DomainError> {
        self.0
            .save(AccessGroup::parse(id, revision, name, users, apps)?)
            .await
    }

    pub async fn remove(&self, id: i64, revision: i64) -> Result<(), DomainError> {
        self.0.remove(id, revision).await
    }
}
