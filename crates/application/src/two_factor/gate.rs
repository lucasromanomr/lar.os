//! The check `Login` runs after a right password.

use std::fmt::Write as _;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, TokenSource, User};
use lar_domain::two_factor::TwoFactorStore;

use super::PendingSignIns;

/// Decides whether a sign-in needs a code and, if so, hands out the challenge that the
/// code is sent with.
#[derive(Clone)]
pub struct SecondFactorGate {
    store: Arc<dyn TwoFactorStore>,
    pending: PendingSignIns,
    tokens: Arc<dyn TokenSource>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for SecondFactorGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecondFactorGate").finish_non_exhaustive()
    }
}

impl SecondFactorGate {
    pub fn new(
        store: Arc<dyn TwoFactorStore>,
        pending: PendingSignIns,
        tokens: Arc<dyn TokenSource>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store,
            pending,
            tokens,
            clock,
        }
    }

    /// A new challenge when `user` turned two-factor on, `None` otherwise.
    pub async fn challenge(&self, user: &User) -> Result<Option<String>, DomainError> {
        let enabled = self.store.record(user.id).await?.is_some_and(|r| r.enabled);
        if !enabled {
            return Ok(None);
        }
        let token = self.tokens.new_token()?;
        let challenge = token.as_bytes().iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
        self.pending
            .insert(challenge.clone(), user.clone(), self.clock.now());
        Ok(Some(challenge))
    }
}
