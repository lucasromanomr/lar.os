//! Second half of adding a passkey: checking what the browser made and storing it.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::passkeys::{NewPasskey, Passkey, PasskeyStore, PasskeyVerifier, RelyingParty};

use super::Ceremonies;

/// Use case: verify the new passkey and keep its public key.
#[derive(Clone)]
pub struct FinishRegistration {
    store: Arc<dyn PasskeyStore>,
    verifier: Arc<dyn PasskeyVerifier>,
    ceremonies: Ceremonies,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for FinishRegistration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FinishRegistration").finish_non_exhaustive()
    }
}

impl FinishRegistration {
    pub fn new(
        store: Arc<dyn PasskeyStore>,
        verifier: Arc<dyn PasskeyVerifier>,
        ceremonies: Ceremonies,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store,
            verifier,
            ceremonies,
            clock,
        }
    }

    /// `name` labels the passkey in the list (the browser and device that made it).
    pub async fn execute(
        &self,
        user_id: i64,
        ceremony: &str,
        rp: &RelyingParty,
        client_data_json: &[u8],
        attestation_object: &[u8],
        name: String,
    ) -> Result<Passkey, DomainError> {
        let now = self.clock.now();
        let pending = self.ceremonies.take(ceremony, now)?;
        if pending.user_id != Some(user_id) || &pending.rp != rp {
            return Err(DomainError::invalid(
                "passkeys_expired",
                "the passkey request expired; try again",
            ));
        }
        let made =
            self.verifier
                .registration(rp, &pending.challenge, client_data_json, attestation_object)?;
        let new = NewPasskey {
            user_id,
            credential_id: made.credential_id,
            public_key: made.public_key,
            sign_count: made.sign_count,
            rp_id: rp.id.clone(),
            name,
            backed_up: made.backed_up,
        };
        self.store.add(&new, now).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::passkeys::fakes::PasskeyFakes;

    #[tokio::test]
    async fn adds_the_passkey_once_per_request() {
        let f = PasskeyFakes::new().await;
        let options = f.begin().execute(&f.user(), f.rp()).await.unwrap();
        assert_eq!(options.user_handle, 1i64.to_be_bytes());
        let added = f
            .finish()
            .execute(1, &options.ceremony, &f.rp(), b"ok", b"att", "Safari".into())
            .await
            .unwrap();
        assert_eq!(
            (added.rp_id.as_str(), added.name.as_str()),
            ("lar.local", "Safari")
        );
        let again = f
            .finish()
            .execute(1, &options.ceremony, &f.rp(), b"ok", b"att", "x".into())
            .await;
        assert_eq!(again.unwrap_err().code(), Some("passkeys_expired"));
        let next = f.begin().execute(&f.user(), f.rp()).await.unwrap();
        assert_eq!(next.exclude, vec![b"cred".to_vec()]);
    }

    #[tokio::test]
    async fn refuses_another_name_or_user_and_bad_answers() {
        let f = PasskeyFakes::new().await;
        let options = f.begin().execute(&f.user(), f.rp()).await.unwrap();
        let other = RelyingParty {
            id: "other.example".into(),
            origin: "https://other.example".into(),
        };
        let err = f
            .finish()
            .execute(1, &options.ceremony, &other, b"ok", b"att", "x".into())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("passkeys_expired"));
        let options = f.begin().execute(&f.user(), f.rp()).await.unwrap();
        let err = f
            .finish()
            .execute(1, &options.ceremony, &f.rp(), b"bad", b"att", "x".into())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("passkeys_rejected"));
    }
}
