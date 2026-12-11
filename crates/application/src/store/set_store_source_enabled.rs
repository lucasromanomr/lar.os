use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{SourceId, StoreSources};

use super::RefreshCatalog;

/// Use case: turn a source on or off. Its saved catalog stays, so turning it
/// back on shows its apps again without downloading.
#[derive(Clone)]
pub struct SetStoreSourceEnabled {
    sources: Arc<dyn StoreSources>,
    refresh: RefreshCatalog,
}

impl std::fmt::Debug for SetStoreSourceEnabled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetStoreSourceEnabled").finish_non_exhaustive()
    }
}

impl SetStoreSourceEnabled {
    pub fn new(sources: Arc<dyn StoreSources>, refresh: RefreshCatalog) -> Self {
        Self { sources, refresh }
    }

    pub async fn execute(&self, id: &SourceId, enabled: bool) -> Result<(), DomainError> {
        self.sources.set_enabled(id, enabled).await?;
        self.refresh.rebuild().await?;
        Ok(())
    }
}
