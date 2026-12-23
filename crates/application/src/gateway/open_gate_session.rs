//! Use case: create an app session tied to a live LarOS session.

use std::{fmt, sync::Arc};

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionDigest, SessionToken, TokenSource};
use lar_domain::gateway::{GateSessionBinding, GateSessionStore, Hostname};

/// Issues a new credential that cannot serve as a LarOS session.
#[derive(Clone)]
pub struct OpenGateSession {
    store: Arc<dyn GateSessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
}

impl fmt::Debug for OpenGateSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenGateSession").finish_non_exhaustive()
    }
}

impl OpenGateSession {
    /// Uses the same clock and randomness as LarOS sign-in.
    pub fn new(
        store: Arc<dyn GateSessionStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self { store, clock, tokens }
    }

    /// Opens a session only if the parent survives the ticket exchange.
    pub async fn execute(
        &self,
        host: &Hostname,
        parent: &SessionDigest,
        binding: GateSessionBinding<'_>,
    ) -> Result<SessionToken, DomainError> {
        let token = self.tokens.new_token()?;
        if self
            .store
            .create(
                &SessionDigest::of(&token),
                host,
                parent,
                binding,
                self.clock.now(),
            )
            .await?
        {
            Ok(token)
        } else {
            Err(DomainError::Unauthorized)
        }
    }
}
