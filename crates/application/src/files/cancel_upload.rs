//! Drops a resumable upload the client gave up on, freeing its disk space.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{UploadId, UploadSessions};

/// Use case: cancel a resumable upload.
#[derive(Clone)]
pub struct CancelUpload {
    sessions: Arc<dyn UploadSessions>,
}

impl std::fmt::Debug for CancelUpload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CancelUpload").finish_non_exhaustive()
    }
}

impl CancelUpload {
    pub fn new(sessions: Arc<dyn UploadSessions>) -> Self {
        Self { sessions }
    }

    pub async fn execute(&self, id: &UploadId) -> Result<(), DomainError> {
        self.sessions.remove(id).await
    }
}
