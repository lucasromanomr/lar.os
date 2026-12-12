//! Manage a single folder's automatic upload colours.
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, UploadTagRules, UploadTagStore};

/// The store belongs to the signed-in user's Files view.
#[derive(Clone)]
pub struct ManageUploadTags(Arc<dyn UploadTagStore>);

impl std::fmt::Debug for ManageUploadTags {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManageUploadTags").finish_non_exhaustive()
    }
}

impl ManageUploadTags {
    pub fn new(store: Arc<dyn UploadTagStore>) -> Self {
        Self(store)
    }

    pub async fn load(&self, dir: &RelativePath) -> Result<UploadTagRules, DomainError> {
        self.0.rules(dir).await
    }

    pub async fn save(&self, dir: &RelativePath, rules: &UploadTagRules) -> Result<(), DomainError> {
        self.0.replace_rules(dir, rules).await
    }
}
