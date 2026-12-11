use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::shared_folders::{FolderGrant, FolderGrantStore};

/// Use case: the folders shared with one account, for the administrators' screen and for the
/// member's own Files sidebar.
#[derive(Clone)]
pub struct ListFolderGrants {
    store: Arc<dyn FolderGrantStore>,
}

impl std::fmt::Debug for ListFolderGrants {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListFolderGrants").finish_non_exhaustive()
    }
}

impl ListFolderGrants {
    pub fn new(store: Arc<dyn FolderGrantStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64) -> Result<Vec<FolderGrant>, DomainError> {
        self.store.list(user_id).await
    }

    /// One shared folder of `user_id`, or `NotFound` (also for another member's).
    pub async fn find(&self, user_id: i64, id: i64) -> Result<FolderGrant, DomainError> {
        self.store
            .find(user_id, id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("shared folder {id}")))
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::files::RelativePath;
    use lar_domain::shared_folders::NewFolderGrant;

    use super::*;
    use crate::shared_folders::fakes::Grants;

    #[tokio::test]
    async fn finds_only_the_members_own_folders() {
        let grants = Arc::new(Grants::default());
        let media = NewFolderGrant {
            path: RelativePath::parse("Media").unwrap(),
            writable: false,
        };
        grants.replace(2, &[media]).await.unwrap();
        let list = ListFolderGrants::new(grants);
        assert_eq!(list.execute(2).await.unwrap().len(), 1);
        assert_eq!(list.find(2, 1).await.unwrap().name(), "Media");
        assert!(list.find(3, 1).await.is_err());
    }
}
