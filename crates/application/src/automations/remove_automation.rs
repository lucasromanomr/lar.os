use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::automations::AutomationStore;

/// Use case: delete an automation.
#[derive(Clone)]
pub struct RemoveAutomation {
    store: Arc<dyn AutomationStore>,
}

impl std::fmt::Debug for RemoveAutomation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveAutomation").finish_non_exhaustive()
    }
}

impl RemoveAutomation {
    pub fn new(store: Arc<dyn AutomationStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        self.store.remove(id).await
    }
}
