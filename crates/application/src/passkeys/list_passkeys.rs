//! The passkeys list in Account.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::passkeys::{Passkey, PasskeyStore};

/// Use case: the user's own passkeys.
#[derive(Clone)]
pub struct ListPasskeys {
    store: Arc<dyn PasskeyStore>,
}

impl std::fmt::Debug for ListPasskeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListPasskeys").finish_non_exhaustive()
    }
}

impl ListPasskeys {
    pub fn new(store: Arc<dyn PasskeyStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64) -> Result<Vec<Passkey>, DomainError> {
        self.store.list(user_id).await
    }
}

/// Use case: remove one of one's own passkeys. The device keeps its copy, but it no longer
/// signs in here.
#[derive(Clone)]
pub struct DeletePasskey {
    store: Arc<dyn PasskeyStore>,
}

impl std::fmt::Debug for DeletePasskey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeletePasskey").finish_non_exhaustive()
    }
}

impl DeletePasskey {
    pub fn new(store: Arc<dyn PasskeyStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64, id: i64) -> Result<(), DomainError> {
        if self.store.delete(user_id, id).await? {
            Ok(())
        } else {
            Err(DomainError::NotFound("passkey".into()))
        }
    }
}
