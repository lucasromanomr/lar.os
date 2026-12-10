use std::sync::Arc;

use lar_domain::auth::Clock;
use lar_domain::imports::{ImportFiles, ImportJobStore, ImportProgressHub, ImportQueue};

use super::ImportCancels;

/// The ports and shared state every import use case needs.
#[derive(Clone)]
pub struct ImportDeps {
    pub store: Arc<dyn ImportJobStore>,
    pub files: Arc<dyn ImportFiles>,
    pub hub: Arc<dyn ImportProgressHub>,
    pub queue: Arc<dyn ImportQueue>,
    pub cancels: ImportCancels,
    pub clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for ImportDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportDeps").finish_non_exhaustive()
    }
}
