use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Entry, EntryKind, RelativePath};
use lar_domain::share_links::{ShareContent, ShareToken};

use super::ShareAccess;
use super::access::hide_missing;

/// Use case (public): list a folder inside a shared folder.
#[derive(Clone)]
pub struct ListSharedFolder {
    access: ShareAccess,
    content: Arc<dyn ShareContent>,
}

impl std::fmt::Debug for ListSharedFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListSharedFolder").finish_non_exhaustive()
    }
}

impl ListSharedFolder {
    /// Wires the use case to its ports.
    pub fn new(access: ShareAccess, content: Arc<dyn ShareContent>) -> Self {
        Self { access, content }
    }

    /// Items of `inner` (relative to the shared folder), folders first, then by
    /// name. A file link is `Invalid`; a locked link `Unauthorized`.
    pub async fn execute(
        &self,
        token: &str,
        grant: Option<&ShareToken>,
        inner: &RelativePath,
    ) -> Result<Vec<Entry>, DomainError> {
        let now = self.access.now();
        let link = self.access.active(token, now).await?;
        self.access.ensure_unlocked(&link, grant, now).await?;
        if !link.is_folder {
            return Err(DomainError::Invalid("this link shares a single file".into()));
        }
        let mut entries = self
            .content
            .list(&link.path, inner)
            .await
            .map_err(hide_missing)?;
        entries.sort_by_cached_key(|e| (e.kind != EntryKind::Dir, e.name.to_lowercase()));
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share_links::fakes::Fakes;

    #[tokio::test]
    async fn lists_folders_only_and_needs_the_password() {
        let f = Fakes::default();
        let folder = f.link("Photos", None, None).await.to_text();
        let names: Vec<_> = f
            .list()
            .execute(&folder, None, &RelativePath::root())
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["sub", "b.jpg"]);

        let file = f.link("a.txt", None, None).await.to_text();
        let err = f
            .list()
            .execute(&file, None, &RelativePath::root())
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));

        let locked = f.link("Photos", Some("long enough"), None).await.to_text();
        let err = f
            .list()
            .execute(&locked, None, &RelativePath::root())
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Unauthorized));
    }
}
