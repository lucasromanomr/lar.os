use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Entry, Trash};

/// Use case: put a trashed item back where it was.
#[derive(Clone)]
pub struct RestoreFromTrash {
    trash: Arc<dyn Trash>,
}

impl std::fmt::Debug for RestoreFromTrash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestoreFromTrash").finish_non_exhaustive()
    }
}

impl RestoreFromTrash {
    pub fn new(trash: Arc<dyn Trash>) -> Self {
        Self { trash }
    }

    pub async fn execute(&self, id: i64) -> Result<Entry, DomainError> {
        self.trash.restore(id).await
    }
}
