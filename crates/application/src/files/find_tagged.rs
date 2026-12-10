use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, SearchResult, TagColor, TagStore};

/// Use case: every item of one colour below a folder, for the sidebar tags.
#[derive(Clone)]
pub struct FindTagged {
    tags: Arc<dyn TagStore>,
}

impl std::fmt::Debug for FindTagged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FindTagged").finish_non_exhaustive()
    }
}

impl FindTagged {
    pub fn new(tags: Arc<dyn TagStore>) -> Self {
        Self { tags }
    }

    pub async fn execute(&self, dir: &RelativePath, color: TagColor) -> Result<SearchResult, DomainError> {
        self.tags.tagged(dir, color).await
    }
}
