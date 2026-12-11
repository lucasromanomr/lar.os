//! In-memory ports shared by the two-factor use-case tests.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{PasswordHasher, User};
use lar_domain::two_factor::{OneTimeCodes, TotpRecord, TotpSecret, TwoFactorStore};

use super::{BeginSetup, ConfirmSetup, FinishSignIn, PendingSignIns, RenewRecoveryCodes, SecondFactorGate};
use crate::account::fakes::MemoryAccount;
use crate::auth::fakes::{Fakes, PlainHasher};

/// The only authenticator code [`FakeCodes`] accepts; it always matches step 7.
pub const GOOD_CODE: &str = "123456";

/// Codes "code-1".."code-10"; hashes are the lower-cased code without dashes.
#[derive(Debug)]
pub struct FakeCodes;

impl OneTimeCodes for FakeCodes {
    fn new_secret(&self) -> Result<TotpSecret, DomainError> {
        Ok(TotpSecret::new("SECRETSECRETSECRET".into()))
    }
    fn setup_uri(&self, secret: &TotpSecret, account: &str) -> Result<String, DomainError> {
        Ok(format!(
            "otpauth://totp/LarOS:{account}?secret={}",
            secret.as_str()
        ))
    }
    fn matching_step(&self, _: &TotpSecret, code: &str, _: SystemTime) -> Result<Option<u64>, DomainError> {
        Ok((code == GOOD_CODE).then_some(7))
    }
    fn new_recovery_codes(&self) -> Result<Vec<String>, DomainError> {
        Ok((1..=10).map(|n| format!("code-{n}")).collect())
    }
    fn recovery_hash(&self, code: &str) -> String {
        code.to_lowercase().replace('-', "")
    }
}

#[derive(Debug, Default)]
struct Entry {
    secret: Option<TotpSecret>,
    enabled: bool,
    last_step: Option<u64>,
    recovery: Vec<(String, bool)>,
}

/// Two-factor rows per user id.
#[derive(Debug, Default)]
pub struct MemoryTwoFactor(Mutex<HashMap<i64, Entry>>);

#[async_trait]
impl TwoFactorStore for MemoryTwoFactor {
    async fn record(&self, user_id: i64) -> Result<Option<TotpRecord>, DomainError> {
        let map = self.0.lock().unwrap();
        Ok(map.get(&user_id).and_then(|e| {
            e.secret.clone().map(|secret| TotpRecord {
                secret,
                enabled: e.enabled,
            })
        }))
    }
    async fn save_pending(&self, user_id: i64, secret: &TotpSecret) -> Result<(), DomainError> {
        let mut map = self.0.lock().unwrap();
        let entry = map.entry(user_id).or_default();
        if !entry.enabled {
            entry.secret = Some(secret.clone());
        }
        Ok(())
    }
    async fn enable(&self, user_id: i64, hashes: &[String]) -> Result<bool, DomainError> {
        let mut map = self.0.lock().unwrap();
        let Some(entry) = map.get_mut(&user_id).filter(|e| e.secret.is_some() && !e.enabled) else {
            return Ok(false);
        };
        entry.enabled = true;
        entry.recovery = hashes.iter().map(|h| (h.clone(), false)).collect();
        Ok(true)
    }
    async fn accept_step(&self, user_id: i64, step: u64) -> Result<bool, DomainError> {
        let mut map = self.0.lock().unwrap();
        let entry = map.entry(user_id).or_default();
        if entry.last_step.is_some_and(|last| last >= step) {
            return Ok(false);
        }
        entry.last_step = Some(step);
        Ok(true)
    }
    async fn use_recovery_code(&self, user_id: i64, hash: &str) -> Result<bool, DomainError> {
        let mut map = self.0.lock().unwrap();
        let entry = map.entry(user_id).or_default();
        let found = entry.recovery.iter_mut().find(|(h, used)| h == hash && !*used);
        Ok(found.map(|(_, used)| *used = true).is_some())
    }
    async fn replace_recovery_codes(&self, user_id: i64, hashes: &[String]) -> Result<(), DomainError> {
        let mut map = self.0.lock().unwrap();
        map.entry(user_id).or_default().recovery = hashes.iter().map(|h| (h.clone(), false)).collect();
        Ok(())
    }
    async fn recovery_codes_left(&self, user_id: i64) -> Result<u32, DomainError> {
        let map = self.0.lock().unwrap();
        let left = map
            .get(&user_id)
            .map_or(0, |e| e.recovery.iter().filter(|(_, used)| !used).count());
        Ok(u32::try_from(left).unwrap())
    }
    async fn disable(&self, user_id: i64) -> Result<bool, DomainError> {
        Ok(self.0.lock().unwrap().remove(&user_id).is_some())
    }
    async fn enabled_users(&self) -> Result<Vec<i64>, DomainError> {
        let map = self.0.lock().unwrap();
        Ok(map.iter().filter(|(_, e)| e.enabled).map(|(id, _)| *id).collect())
    }
}

/// User 1 "lucas" with password "old-password", in both the auth and account fakes.
#[derive(Debug)]
pub struct TwoFactorFakes {
    pub auth: Fakes,
    pub accounts: Arc<MemoryAccount>,
    pub store: Arc<MemoryTwoFactor>,
    pub pending: PendingSignIns,
}

impl TwoFactorFakes {
    pub async fn new() -> Self {
        Self {
            auth: Fakes::with_user("lucas", "old-password").await,
            accounts: Arc::default(),
            store: Arc::default(),
            pending: PendingSignIns::default(),
        }
    }

    /// Two-factor turned on with the ten fake recovery codes.
    pub async fn enabled() -> Self {
        let f = Self::new().await;
        f.begin().execute(&f.user(), "old-password").await.unwrap();
        f.confirm().execute(1, GOOD_CODE).await.unwrap();
        // Let the next GOOD_CODE count as a new step.
        f.store.0.lock().unwrap().get_mut(&1).unwrap().last_step = None;
        f
    }

    pub fn user(&self) -> User {
        self.auth.users.0.lock().unwrap()[0].user.clone()
    }

    pub fn hasher(&self) -> Arc<dyn PasswordHasher> {
        Arc::new(PlainHasher)
    }

    pub fn begin(&self) -> BeginSetup {
        BeginSetup::new(
            self.store.clone(),
            Arc::new(FakeCodes),
            self.accounts.clone(),
            self.hasher(),
        )
    }

    pub fn confirm(&self) -> ConfirmSetup {
        ConfirmSetup::new(self.store.clone(), Arc::new(FakeCodes), self.auth.clock.clone())
    }

    pub fn renew(&self) -> RenewRecoveryCodes {
        RenewRecoveryCodes::new(
            self.store.clone(),
            Arc::new(FakeCodes),
            self.accounts.clone(),
            self.hasher(),
        )
    }

    pub fn gate(&self) -> SecondFactorGate {
        SecondFactorGate::new(
            self.store.clone(),
            self.pending.clone(),
            self.auth.tokens.clone(),
            self.auth.clock.clone(),
        )
    }

    pub async fn challenge(&self) -> String {
        self.gate().challenge(&self.user()).await.unwrap().unwrap()
    }

    pub fn finish(&self) -> FinishSignIn {
        FinishSignIn::new(
            self.pending.clone(),
            self.store.clone(),
            Arc::new(FakeCodes),
            self.auth.sessions.clone(),
            self.auth.clock.clone(),
            self.auth.tokens.clone(),
        )
    }
}
