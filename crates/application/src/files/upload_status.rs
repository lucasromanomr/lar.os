//! Tells a client how much of its resumable upload arrived, so it resumes from there.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{UploadId, UploadSession, UploadSessions};

/// Use case: look up a resumable upload.
#[derive(Clone)]
pub struct UploadStatus {
    sessions: Arc<dyn UploadSessions>,
}

impl std::fmt::Debug for UploadStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UploadStatus").finish_non_exhaustive()
    }
}

impl UploadStatus {
    pub fn new(sessions: Arc<dyn UploadSessions>) -> Self {
        Self { sessions }
    }

    pub async fn execute(&self, id: &UploadId) -> Result<UploadSession, DomainError> {
        self.sessions.get(id).await
    }
}
