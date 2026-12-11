use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::automations::{Automation, AutomationPatch, AutomationStore};

/// Use case: rename an automation or turn it on or off.
#[derive(Clone)]
pub struct UpdateAutomation {
    store: Arc<dyn AutomationStore>,
}

impl std::fmt::Debug for UpdateAutomation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateAutomation").finish_non_exhaustive()
    }
}

impl UpdateAutomation {
    pub fn new(store: Arc<dyn AutomationStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, id: i64, patch: AutomationPatch) -> Result<Automation, DomainError> {
        self.store.update(id, &patch).await
    }
}
