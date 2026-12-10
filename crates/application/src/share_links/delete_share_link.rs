use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::share_links::{ShareLinkId, ShareLinkRepository};

/// Use case: revoke a link; it stops working at once.
#[derive(Clone)]
pub struct DeleteShareLink {
    repo: Arc<dyn ShareLinkRepository>,
}

impl std::fmt::Debug for DeleteShareLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteShareLink").finish_non_exhaustive()
    }
}

impl DeleteShareLink {
    /// Wires the use case to the link store.
    pub fn new(repo: Arc<dyn ShareLinkRepository>) -> Self {
        Self { repo }
    }

    /// Deletes the link and its unlock grants; `NotFound` for an unknown id.
    pub async fn execute(&self, id: ShareLinkId) -> Result<(), DomainError> {
        self.repo.delete(id).await
    }
}
