//! In-memory ports for exercising the credential worker.

#![allow(clippy::unwrap_used)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::UNIX_EPOCH;

use async_trait::async_trait;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::*;

pub(super) struct Fixture {
    pub(super) store: Arc<Store>,
    pub(super) provider: Arc<Provider>,
    pub(super) clock: Arc<FixtureClock>,
    pub(super) notifications: Arc<Notifications>,
}

impl Fixture {
    pub(super) fn new(remaining: u64) -> Self {
        Self {
            store: Arc::new(Store {
                value: Mutex::new(SavedCredential::OAuth(grant(OLD, remaining))),
                fail_save: AtomicBool::new(false),
                fail_load: AtomicBool::new(false),
            }),
            provider: Arc::new(Provider::default()),
            clock: Arc::new(FixtureClock(AtomicU64::new(1000))),
            notifications: Arc::new(Notifications::default()),
        }
    }

    pub(super) fn start(&self) -> (CredentialService, JoinHandle<()>) {
        let (credentials, worker) = self.parts();
        (credentials, tokio::spawn(worker.run()))
    }

    pub(super) fn parts(&self) -> (CredentialService, CredentialWorker) {
        CredentialService::new(
            self.store.clone(),
            self.provider.clone(),
            self.clock.clone(),
            self.notifications.clone(),
        )
    }

    pub(super) fn refreshes(&self) -> Vec<String> {
        self.provider.refreshes.lock().unwrap().clone()
    }

    pub(super) fn revoked(&self) -> Vec<String> {
        self.provider.revoked.lock().unwrap().clone()
    }
}

pub(super) fn grant(refresh: &str, remaining: u64) -> OAuthGrant {
    OAuthGrant {
        access: ApiToken::from_grant("original-access.fixture").unwrap(),
        refresh: RefreshToken::parse(refresh).unwrap(),
        obtained_at: UNIX_EPOCH + Duration::from_secs(999),
        expires_at: UNIX_EPOCH + Duration::from_secs(1000 + remaining),
        reconnect_needed: false,
    }
}

pub(super) struct Store {
    value: Mutex<SavedCredential>,
    pub(super) fail_save: AtomicBool,
    pub(super) fail_load: AtomicBool,
}

impl Store {
    pub(super) fn mark_unreadable(&self) {
        *self.value.lock().unwrap() = SavedCredential::UnreadableOAuth;
    }
}

#[async_trait]
impl CloudflareCredentialStore for Store {
    async fn load(&self) -> Result<SavedCredential, DomainError> {
        if self.fail_load.load(Relaxed) {
            return Err(DomainError::Unavailable("test database"));
        }
        Ok(match &*self.value.lock().unwrap() {
            SavedCredential::None => SavedCredential::None,
            SavedCredential::ApiKey(key) => SavedCredential::ApiKey(key.clone()),
            SavedCredential::OAuth(grant) => SavedCredential::OAuth(grant.clone()),
            SavedCredential::UnreadableOAuth => SavedCredential::UnreadableOAuth,
        })
    }
    async fn save_grant(&self, grant: &OAuthGrant) -> Result<(), DomainError> {
        if self.fail_save.load(Relaxed) {
            return Err(DomainError::Unavailable("test store"));
        }
        *self.value.lock().unwrap() = SavedCredential::OAuth(grant.clone());
        Ok(())
    }
    async fn save_key(&self, key: &ApiToken) -> Result<(), DomainError> {
        *self.value.lock().unwrap() = SavedCredential::ApiKey(key.clone());
        Ok(())
    }
    async fn clear_grant(&self) -> Result<(), DomainError> {
        *self.value.lock().unwrap() = SavedCredential::None;
        Ok(())
    }
    async fn clear(&self) -> Result<(), DomainError> {
        self.clear_grant().await
    }
}

#[derive(Default)]
pub(super) struct Provider {
    refreshes: Mutex<Vec<String>>,
    revoked: Mutex<Vec<String>>,
    pub(super) invalid: AtomicBool,
    pub(super) network_failure: AtomicBool,
    pub(super) omit_refresh_token: AtomicBool,
    pub(super) revoke_failure: AtomicBool,
    pub(super) pause: AtomicBool,
    pub(super) entered: Notify,
    pub(super) resume: Notify,
}

#[async_trait]
impl CloudflareOAuth for Provider {
    fn available(&self) -> bool {
        true
    }
    fn issuer(&self) -> &str {
        "https://issuer.example.com"
    }
    fn authorization_url(&self, _: &str, _: &str) -> String {
        unreachable!()
    }
    async fn exchange(&self, _: &str, _: &str) -> Result<OAuthTokens, DomainError> {
        unreachable!()
    }
    async fn refresh(&self, refresh: &RefreshToken) -> Result<RefreshOutcome, DomainError> {
        self.refreshes.lock().unwrap().push(refresh.expose().into());
        if self.pause.load(Relaxed) {
            self.entered.notify_one();
            self.resume.notified().await;
        }
        if self.network_failure.load(Relaxed) {
            return Err(DomainError::Unavailable("test network"));
        }
        if self.invalid.load(Relaxed) {
            return Ok(RefreshOutcome::InvalidGrant);
        }
        Ok(RefreshOutcome::Rotated(OAuthTokens {
            access: ApiToken::from_grant("rotated-access.fixture").unwrap(),
            refresh: (!self.omit_refresh_token.load(Relaxed)).then(|| RefreshToken::parse(ROTATED).unwrap()),
            lifetime: Duration::from_secs(3600),
            scope: None,
        }))
    }
    async fn revoke(&self, refresh: &RefreshToken) -> Result<(), DomainError> {
        self.revoked.lock().unwrap().push(refresh.expose().to_owned());
        if self.revoke_failure.load(Relaxed) {
            return Err(DomainError::Unavailable("test revoke endpoint"));
        }
        Ok(())
    }
    async fn revoke_access(&self, _: &ApiToken) -> Result<(), DomainError> {
        unreachable!()
    }
}

pub(super) struct FixtureClock(pub(super) AtomicU64);
impl Clock for FixtureClock {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.0.load(Relaxed))
    }
}

#[derive(Default)]
pub(super) struct Notifications(pub(super) Mutex<Vec<NewNotification>>);
#[async_trait]
impl Notifier for Notifications {
    async fn notify(&self, event: NewNotification) {
        self.0.lock().unwrap().push(event);
    }
}
