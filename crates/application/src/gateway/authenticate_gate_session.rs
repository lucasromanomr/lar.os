//! Use case: find the current LarOS user of a host-scoped app session.

use std::{fmt, sync::Arc};

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionDigest, SessionToken, User};
use lar_domain::gateway::{GateSessionStore, Hostname};

/// Authenticates a gate token only with its original host and live parent.
#[derive(Clone)]
pub struct AuthenticateGateSession {
    store: Arc<dyn GateSessionStore>,
    clock: Arc<dyn Clock>,
}

impl fmt::Debug for AuthenticateGateSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthenticateGateSession").finish_non_exhaustive()
    }
}

impl AuthenticateGateSession {
    /// Checks expiry with the same clock as LarOS sign-in.
    pub fn new(store: Arc<dyn GateSessionStore>, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    /// Reads the parent user's current permissions identity from the store.
    pub async fn execute(
        &self,
        token: &SessionToken,
        host: &Hostname,
        app_id: Option<&str>,
    ) -> Result<Option<User>, DomainError> {
        self.store
            .find_user(&SessionDigest::of(token), host, app_id, self.clock.now())
            .await
    }
}
