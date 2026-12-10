use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{Trash, TrashItem};

/// Use case: show what is in the trash, newest first.
#[derive(Clone)]
pub struct ListTrash {
    trash: Arc<dyn Trash>,
}

impl std::fmt::Debug for ListTrash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListTrash").finish_non_exhaustive()
    }
}

impl ListTrash {
    pub fn new(trash: Arc<dyn Trash>) -> Self {
        Self { trash }
    }

    pub async fn execute(&self) -> Result<Vec<TrashItem>, DomainError> {
        self.trash.list().await
    }
}
