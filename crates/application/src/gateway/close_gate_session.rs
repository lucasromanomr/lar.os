//! Use case: end a LarOS-derived sign-in on one app host.

use std::{fmt, sync::Arc};

use lar_domain::DomainError;
use lar_domain::auth::{SessionDigest, SessionToken};
use lar_domain::gateway::{GateSessionStore, Hostname};

/// Revokes a gate session without signing its parent out of LarOS.
#[derive(Clone)]
pub struct CloseGateSession {
    store: Arc<dyn GateSessionStore>,
}

impl fmt::Debug for CloseGateSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloseGateSession").finish_non_exhaustive()
    }
}

impl CloseGateSession {
    /// Uses only the host-scoped session store.
    pub fn new(store: Arc<dyn GateSessionStore>) -> Self {
        Self { store }
    }

    /// Revokes the sign-in identified by this token and host.
    pub async fn execute(&self, token: &SessionToken, host: &Hostname) -> Result<(), DomainError> {
        self.store.delete(&SessionDigest::of(token), host).await
    }
}
