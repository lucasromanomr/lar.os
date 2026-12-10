//! In-memory HTTP-01 proofs shared between issuance and the public route.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Pending HTTP-01 proofs: token → key authorization. Shared by the issuing use
/// case (writes) and the `/.well-known/acme-challenge/` route (reads).
#[derive(Debug, Clone, Default)]
pub struct Http01Tokens {
    // Only a handful of entries live here, for the minutes an order takes.
    pending: Arc<Mutex<HashMap<String, String>>>,
}

impl Http01Tokens {
    pub fn insert(&self, token: &str, key_authorization: &str) {
        self.map().insert(token.to_owned(), key_authorization.to_owned());
    }

    pub fn remove(&self, token: &str) {
        self.map().remove(token);
    }

    /// The answer for `token`, if an order is waiting on it.
    pub fn answer(&self, token: &str) -> Option<String> {
        self.map().get(token).cloned()
    }

    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
