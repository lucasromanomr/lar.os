//! First half of signing in with a passkey.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, TokenSource};
use lar_domain::passkeys::RelyingParty;

use super::Ceremonies;

/// What the browser needs for `navigator.credentials.get()`; no user yet, the passkey says who.
#[derive(Debug, Clone)]
pub struct SignInOptions {
    pub ceremony: String,
    pub challenge: Vec<u8>,
    pub rp_id: String,
}

/// Use case: a challenge for a passkey sign-in on the current name.
#[derive(Clone)]
pub struct BeginPasskeySignIn {
    ceremonies: Ceremonies,
    tokens: Arc<dyn TokenSource>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for BeginPasskeySignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BeginPasskeySignIn").finish_non_exhaustive()
    }
}

impl BeginPasskeySignIn {
    pub fn new(ceremonies: Ceremonies, tokens: Arc<dyn TokenSource>, clock: Arc<dyn Clock>) -> Self {
        Self {
            ceremonies,
            tokens,
            clock,
        }
    }

    // shortcut: anyone may ask for challenges; each is 32 bytes and the map drops expired ones
    // on every insert, so a flood costs memory only for five minutes.
    pub fn execute(&self, rp: RelyingParty) -> Result<SignInOptions, DomainError> {
        let rp_id = rp.id.clone();
        let (ceremony, challenge) = self.ceremonies.start(&*self.tokens, rp, None, self.clock.now())?;
        Ok(SignInOptions {
            ceremony,
            challenge,
            rp_id,
        })
    }
}
