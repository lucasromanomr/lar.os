use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::Trash;

/// Use case: delete a trashed item for good.
#[derive(Clone)]
pub struct DeleteFromTrash {
    trash: Arc<dyn Trash>,
}

impl std::fmt::Debug for DeleteFromTrash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteFromTrash").finish_non_exhaustive()
    }
}

impl DeleteFromTrash {
    pub fn new(trash: Arc<dyn Trash>) -> Self {
        Self { trash }
    }

    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        self.trash.purge(id).await
    }
}
