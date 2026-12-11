use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::vms::VmName;

use super::CreationBoard;

/// Use case: clear a failed creation from the list.
#[derive(Debug, Clone)]
pub struct DismissVmCreation {
    board: Arc<CreationBoard>,
}

impl DismissVmCreation {
    pub fn new(board: Arc<CreationBoard>) -> Self {
        Self { board }
    }

    pub fn execute(&self, name: &VmName) -> Result<(), DomainError> {
        if self.board.dismiss(name) {
            Ok(())
        } else {
            Err(DomainError::NotFound(format!("failed creation of {name}")))
        }
    }
}
