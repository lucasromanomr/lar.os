//! "Get Info": how many files and folders an item holds and how much space they take.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, TreeInfo, TreeMeasurer};

/// Use case: measure a file or a folder tree.
#[derive(Clone)]
pub struct GetEntryInfo {
    measurer: Arc<dyn TreeMeasurer>,
}

impl std::fmt::Debug for GetEntryInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetEntryInfo").finish_non_exhaustive()
    }
}

impl GetEntryInfo {
    pub fn new(measurer: Arc<dyn TreeMeasurer>) -> Self {
        Self { measurer }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<TreeInfo, DomainError> {
        self.measurer.measure(path).await
    }
}
