//! In-memory ports shared by the passkey use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::User;
use lar_domain::passkeys::{
    NewPasskey, Passkey, PasskeyStore, PasskeyVerifier, RelyingParty, VerifiedCredential,
};

use super::{BeginPasskeySignIn, BeginRegistration, Ceremonies, FinishRegistration, PasskeySignIn};
use crate::auth::fakes::Fakes;

/// Accepts a client data of exactly "ok"; registers credential "cred".
#[derive(Debug)]
pub struct FakeVerifier;

impl PasskeyVerifier for FakeVerifier {
    fn registration(
        &self,
        _: &RelyingParty,
        _: &[u8],
        client: &[u8],
        _: &[u8],
    ) -> Result<VerifiedCredential, DomainError> {
        if client != b"ok" {
            return Err(DomainError::invalid("passkeys_rejected", "no"));
        }
        Ok(VerifiedCredential {
            credential_id: b"cred".to_vec(),
            public_key: b"key".to_vec(),
            sign_count: 0,
            backed_up: true,
        })
    }
    fn assertion(
        &self,
        _: &RelyingParty,
        _: &[u8],
        client: &[u8],
        _: &[u8],
        _: &[u8],
        _: &[u8],
        _: u32,
    ) -> Result<u32, DomainError> {
        if client == b"ok" {
            Ok(0)
        } else {
            Err(DomainError::invalid("passkeys_rejected", "no"))
        }
    }
}

/// Passkeys of user 1.
#[derive(Debug)]
pub struct MemoryPasskeys {
    rows: Mutex<Vec<Passkey>>,
    owner: User,
}

#[async_trait]
impl PasskeyStore for MemoryPasskeys {
    async fn list(&self, user_id: i64) -> Result<Vec<Passkey>, DomainError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.user_id == user_id)
            .cloned()
            .collect())
    }
    async fn add(&self, new: &NewPasskey, now: SystemTime) -> Result<Passkey, DomainError> {
        let mut rows = self.rows.lock().unwrap();
        let passkey = Passkey {
            id: i64::try_from(rows.len()).unwrap() + 1,
            user_id: new.user_id,
            credential_id: new.credential_id.clone(),
            public_key: new.public_key.clone(),
            sign_count: new.sign_count,
            rp_id: new.rp_id.clone(),
            name: new.name.clone(),
            backed_up: new.backed_up,
            created_at: now,
            last_used_at: None,
        };
        rows.push(passkey.clone());
        Ok(passkey)
    }
    async fn find(&self, credential_id: &[u8]) -> Result<Option<(Passkey, User)>, DomainError> {
        let rows = self.rows.lock().unwrap();
        Ok(rows
            .iter()
            .find(|p| p.credential_id == credential_id)
            .map(|p| (p.clone(), self.owner.clone())))
    }
    async fn record_use(&self, id: i64, count: u32, now: SystemTime) -> Result<(), DomainError> {
        let mut rows = self.rows.lock().unwrap();
        if let Some(p) = rows.iter_mut().find(|p| p.id == id) {
            p.sign_count = count;
            p.last_used_at = Some(now);
        }
        Ok(())
    }
    async fn delete(&self, user_id: i64, id: i64) -> Result<bool, DomainError> {
        let mut rows = self.rows.lock().unwrap();
        let before = rows.len();
        rows.retain(|p| !(p.user_id == user_id && p.id == id));
        Ok(rows.len() < before)
    }
}

#[derive(Debug)]
pub struct PasskeyFakes {
    pub auth: Fakes,
    pub store: Arc<MemoryPasskeys>,
    pub ceremonies: Ceremonies,
}

impl PasskeyFakes {
    pub async fn new() -> Self {
        let auth = Fakes::with_user("lucas", "old-password").await;
        let owner = auth.users.0.lock().unwrap()[0].user.clone();
        Self {
            auth,
            store: Arc::new(MemoryPasskeys {
                rows: Mutex::default(),
                owner,
            }),
            ceremonies: Ceremonies::default(),
        }
    }

    pub async fn with_passkey() -> Self {
        let f = Self::new().await;
        let options = f.begin().execute(&f.user(), f.rp()).await.unwrap();
        f.finish()
            .execute(1, &options.ceremony, &f.rp(), b"ok", b"att", "Safari".into())
            .await
            .unwrap();
        f
    }

    pub fn user(&self) -> User {
        self.auth.users.0.lock().unwrap()[0].user.clone()
    }

    pub fn rp(&self) -> RelyingParty {
        RelyingParty {
            id: "lar.local".into(),
            origin: "https://lar.local".into(),
        }
    }

    pub fn begin(&self) -> BeginRegistration {
        BeginRegistration::new(
            self.store.clone(),
            self.ceremonies.clone(),
            self.auth.tokens.clone(),
            self.auth.clock.clone(),
        )
    }

    pub fn finish(&self) -> FinishRegistration {
        FinishRegistration::new(
            self.store.clone(),
            Arc::new(FakeVerifier),
            self.ceremonies.clone(),
            self.auth.clock.clone(),
        )
    }

    pub fn begin_sign_in(&self) -> BeginPasskeySignIn {
        BeginPasskeySignIn::new(
            self.ceremonies.clone(),
            self.auth.tokens.clone(),
            self.auth.clock.clone(),
        )
    }

    pub fn sign_in(&self) -> PasskeySignIn {
        PasskeySignIn::new(
            self.store.clone(),
            Arc::new(FakeVerifier),
            self.ceremonies.clone(),
            self.auth.sessions.clone(),
            self.auth.clock.clone(),
            self.auth.tokens.clone(),
        )
    }
}
