//! Second half of signing in with a passkey.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionReach, SessionStore, TokenSource};
use lar_domain::passkeys::{PasskeyStore, PasskeyVerifier, RelyingParty};

use super::Ceremonies;
use crate::auth::{SignedIn, start_session};

/// What `navigator.credentials.get()` answered, decoded.
#[derive(Debug, Clone)]
pub struct PasskeyAssertion {
    pub credential_id: Vec<u8>,
    pub client_data_json: Vec<u8>,
    pub authenticator_data: Vec<u8>,
    pub signature: Vec<u8>,
    pub user_handle: Option<Vec<u8>>,
}

/// Use case: check the signature with the stored key and open a session. A passkey proves
/// both the device and the user (Face ID, fingerprint or PIN), so no password or two-factor
/// code is asked.
#[derive(Clone)]
pub struct PasskeySignIn {
    store: Arc<dyn PasskeyStore>,
    verifier: Arc<dyn PasskeyVerifier>,
    ceremonies: Ceremonies,
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
}

impl std::fmt::Debug for PasskeySignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasskeySignIn").finish_non_exhaustive()
    }
}

fn rejected() -> DomainError {
    DomainError::invalid("passkeys_rejected", "the passkey was not accepted")
}

impl PasskeySignIn {
    pub fn new(
        store: Arc<dyn PasskeyStore>,
        verifier: Arc<dyn PasskeyVerifier>,
        ceremonies: Ceremonies,
        sessions: Arc<dyn SessionStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            store,
            verifier,
            ceremonies,
            sessions,
            clock,
            tokens,
        }
    }

    pub async fn execute(
        &self,
        ceremony: &str,
        rp: &RelyingParty,
        answer: &PasskeyAssertion,
        reach: SessionReach,
    ) -> Result<SignedIn, DomainError> {
        let now = self.clock.now();
        let pending = self.ceremonies.take(ceremony, now)?;
        if &pending.rp != rp || pending.user_id.is_some() {
            return Err(rejected());
        }
        let Some((passkey, user)) = self.store.find(&answer.credential_id).await? else {
            return Err(DomainError::invalid(
                "passkeys_unknown",
                "this passkey is not registered here",
            ));
        };
        let handle_matches = answer
            .user_handle
            .as_deref()
            .is_none_or(|h| h == user.id.to_be_bytes());
        if passkey.rp_id != rp.id || !handle_matches {
            return Err(rejected());
        }
        let count = self.verifier.assertion(
            rp,
            &pending.challenge,
            &answer.client_data_json,
            &answer.authenticator_data,
            &answer.signature,
            &passkey.public_key,
            passkey.sign_count,
        )?;
        self.store.record_use(passkey.id, count, now).await?;
        start_session(&*self.sessions, &*self.clock, &*self.tokens, user, reach).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::passkeys::fakes::PasskeyFakes;

    fn answer(client: &[u8], credential: &[u8]) -> PasskeyAssertion {
        PasskeyAssertion {
            credential_id: credential.to_vec(),
            client_data_json: client.to_vec(),
            authenticator_data: vec![],
            signature: vec![],
            user_handle: Some(1i64.to_be_bytes().to_vec()),
        }
    }

    #[tokio::test]
    async fn a_registered_passkey_opens_a_session() {
        let f = PasskeyFakes::with_passkey().await;
        let options = f.begin_sign_in().execute(f.rp()).unwrap();
        let signed_in = f
            .sign_in()
            .execute(
                &options.ceremony,
                &f.rp(),
                &answer(b"ok", b"cred"),
                SessionReach::Home,
            )
            .await
            .unwrap();
        assert_eq!(signed_in.user.id, 1);
        assert!(f.store.list(1).await.unwrap()[0].last_used_at.is_some());
    }

    #[tokio::test]
    async fn unknown_passkeys_bad_signatures_and_other_names_fail() {
        let f = PasskeyFakes::with_passkey().await;
        let try_it = |client: &'static [u8], cred: &'static [u8], rp: RelyingParty| {
            let f = &f;
            async move {
                let options = f.begin_sign_in().execute(rp.clone()).unwrap();
                f.sign_in()
                    .execute(&options.ceremony, &rp, &answer(client, cred), SessionReach::Home)
                    .await
                    .unwrap_err()
                    .code()
            }
        };
        assert_eq!(try_it(b"ok", b"nope", f.rp()).await, Some("passkeys_unknown"));
        assert_eq!(try_it(b"bad", b"cred", f.rp()).await, Some("passkeys_rejected"));
        let other = RelyingParty {
            id: "other.example".into(),
            origin: "https://other.example".into(),
        };
        assert_eq!(try_it(b"ok", b"cred", other).await, Some("passkeys_rejected"));
    }
}
