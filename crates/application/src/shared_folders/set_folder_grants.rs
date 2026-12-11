use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::shared_folders::{FolderGrant, FolderGrantStore, NewFolderGrant, check_grants};

/// Use case: an administrator replaces the folders shared with a member.
#[derive(Clone)]
pub struct SetFolderGrants {
    store: Arc<dyn FolderGrantStore>,
}

impl std::fmt::Debug for SetFolderGrants {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetFolderGrants").finish_non_exhaustive()
    }
}

impl SetFolderGrants {
    pub fn new(store: Arc<dyn FolderGrantStore>) -> Self {
        Self { store }
    }

    pub async fn execute(
        &self,
        user_id: i64,
        grants: &[NewFolderGrant],
    ) -> Result<Vec<FolderGrant>, DomainError> {
        check_grants(grants)?;
        self.store.replace(user_id, grants).await?;
        self.store.list(user_id).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::files::RelativePath;

    use super::*;
    use crate::shared_folders::fakes::Grants;

    fn grant(path: &str, writable: bool) -> NewFolderGrant {
        NewFolderGrant {
            path: RelativePath::parse(path).unwrap(),
            writable,
        }
    }

    #[tokio::test]
    async fn replaces_after_checking() {
        let set = SetFolderGrants::new(Arc::new(Grants::default()));
        let stored = set
            .execute(2, &[grant("Media", false), grant("Docs", true)])
            .await
            .unwrap();
        assert_eq!(stored.len(), 2);
        assert!(set.execute(2, &[grant("", true)]).await.is_err());
        assert!(set.execute(404, &[]).await.is_err());
    }
}
