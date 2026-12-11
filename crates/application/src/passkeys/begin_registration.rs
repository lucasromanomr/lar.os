//! First half of adding a passkey: the options for `navigator.credentials.create()`.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, TokenSource, User};
use lar_domain::passkeys::{PasskeyStore, RelyingParty};

use super::Ceremonies;

/// What the browser needs to make a passkey.
#[derive(Debug, Clone)]
pub struct RegistrationOptions {
    /// Sent back with the answer.
    pub ceremony: String,
    pub challenge: Vec<u8>,
    pub rp_id: String,
    /// WebAuthn user handle: the user id as 8 bytes, so sign-in knows whose passkey it is.
    pub user_handle: Vec<u8>,
    pub user_name: String,
    /// The user's passkeys for this name, so the same device is not registered twice.
    pub exclude: Vec<Vec<u8>>,
}

/// Use case: start adding a passkey for the signed-in user on the current name.
#[derive(Clone)]
pub struct BeginRegistration {
    store: Arc<dyn PasskeyStore>,
    ceremonies: Ceremonies,
    tokens: Arc<dyn TokenSource>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for BeginRegistration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BeginRegistration").finish_non_exhaustive()
    }
}

impl BeginRegistration {
    pub fn new(
        store: Arc<dyn PasskeyStore>,
        ceremonies: Ceremonies,
        tokens: Arc<dyn TokenSource>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store,
            ceremonies,
            tokens,
            clock,
        }
    }

    pub async fn execute(&self, user: &User, rp: RelyingParty) -> Result<RegistrationOptions, DomainError> {
        let exclude = self
            .store
            .list(user.id)
            .await?
            .into_iter()
            .filter(|p| p.rp_id == rp.id)
            .map(|p| p.credential_id)
            .collect();
        let rp_id = rp.id.clone();
        let (ceremony, challenge) =
            self.ceremonies
                .start(&*self.tokens, rp, Some(user.id), self.clock.now())?;
        Ok(RegistrationOptions {
            ceremony,
            challenge,
            rp_id,
            user_handle: user.id.to_be_bytes().to_vec(),
            user_name: user.username.to_string(),
            exclude,
        })
    }
}
