use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::automations::{Automation, AutomationStore};

/// Use case: every automation, oldest first, with how its last run went.
#[derive(Clone)]
pub struct ListAutomations {
    store: Arc<dyn AutomationStore>,
}

impl std::fmt::Debug for ListAutomations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListAutomations").finish_non_exhaustive()
    }
}

impl ListAutomations {
    pub fn new(store: Arc<dyn AutomationStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Vec<Automation>, DomainError> {
        self.store.list().await
    }
}
