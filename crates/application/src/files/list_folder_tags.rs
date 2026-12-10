use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, TagStore, Tags};

/// Use case: the tags of the items in one folder, to draw their colour dots.
#[derive(Clone)]
pub struct ListFolderTags {
    tags: Arc<dyn TagStore>,
}

impl std::fmt::Debug for ListFolderTags {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListFolderTags").finish_non_exhaustive()
    }
}

impl ListFolderTags {
    pub fn new(tags: Arc<dyn TagStore>) -> Self {
        Self { tags }
    }

    pub async fn execute(&self, dir: &RelativePath) -> Result<Vec<(String, Tags)>, DomainError> {
        self.tags.tags_in(dir).await
    }
}
