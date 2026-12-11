//! Use cases of the shared folders feature: which folders each member gets, and how.

mod list_folder_grants;
mod set_folder_grants;

pub use list_folder_grants::ListFolderGrants;
pub use set_folder_grants::SetFolderGrants;

#[cfg(test)]
pub(crate) mod fakes {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use lar_domain::DomainError;
    use lar_domain::shared_folders::{FolderGrant, FolderGrantStore, NewFolderGrant};

    /// Grants in memory, numbered in the order they were stored; user 404 does not exist.
    #[derive(Default)]
    pub struct Grants(pub Mutex<HashMap<i64, Vec<FolderGrant>>>);

    #[async_trait]
    impl FolderGrantStore for Grants {
        async fn list(&self, user_id: i64) -> Result<Vec<FolderGrant>, DomainError> {
            Ok(self.0.lock().unwrap().get(&user_id).cloned().unwrap_or_default())
        }

        async fn find(&self, user_id: i64, id: i64) -> Result<Option<FolderGrant>, DomainError> {
            Ok(self.list(user_id).await?.into_iter().find(|g| g.id == id))
        }

        async fn replace(&self, user_id: i64, grants: &[NewFolderGrant]) -> Result<(), DomainError> {
            if user_id == 404 {
                return Err(DomainError::NotFound(format!("user {user_id}")));
            }
            let stored = grants
                .iter()
                .zip(1..)
                .map(|(g, id)| FolderGrant {
                    id,
                    path: g.path.clone(),
                    writable: g.writable,
                })
                .collect();
            self.0.lock().unwrap().insert(user_id, stored);
            Ok(())
        }
    }
}
