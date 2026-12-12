//! "Get Info": how many files and folders an item holds and how much space they take.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{FolderBindings, RelativePath, TreeInfo, TreeMeasurer};

/// Use case: measure a file or a folder tree.
#[derive(Clone)]
pub struct GetEntryInfo {
    bindings: Option<Arc<dyn FolderBindings>>,
    measurer: Arc<dyn TreeMeasurer>,
}

impl std::fmt::Debug for GetEntryInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetEntryInfo").finish_non_exhaustive()
    }
}

impl GetEntryInfo {
    pub fn new(measurer: Arc<dyn TreeMeasurer>) -> Self {
        Self {
            measurer,
            bindings: None,
        }
    }

    /// Include installed apps in path checks for this Files view.
    pub fn with_bindings(mut self, bindings: Arc<dyn FolderBindings>) -> Self {
        self.bindings = Some(bindings);
        self
    }

    /// Only administrator views are wired to return app names.
    pub async fn mounted_by(&self, path: &RelativePath) -> Result<Vec<String>, DomainError> {
        match &self.bindings {
            Some(bindings) => bindings.mounted_by(path).await,
            None => Ok(Vec::new()),
        }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<TreeInfo, DomainError> {
        self.measurer.measure(path).await
    }
}
