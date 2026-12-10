use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{ByteRange, Download, FileStore, RelativePath};

/// Use case: send a file, whole or one byte range of it.
#[derive(Clone)]
pub struct DownloadFile {
    store: Arc<dyn FileStore>,
}

impl std::fmt::Debug for DownloadFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadFile").finish_non_exhaustive()
    }
}

impl DownloadFile {
    pub fn new(store: Arc<dyn FileStore>) -> Self {
        Self { store }
    }

    pub async fn execute(
        &self,
        path: &RelativePath,
        range: Option<ByteRange>,
    ) -> Result<Download, DomainError> {
        self.store.download(path, range).await
    }
}
