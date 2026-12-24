//! Fake OAuth client and credential store for Cloudflare route tests.

use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::Duration;

use lar_api::cloudflare::CloudflareOAuthState;
use lar_application::cloudflare::{
    CredentialService, FinishCloudflareOAuth, OAuthPending, StartCloudflareOAuth,
};
use lar_domain::cloudflare::{
    CloudflareCredentialStore, CloudflareOAuth, OAUTH_SCOPES, OAuthGrant, OAuthTokens, RefreshOutcome,
    RefreshToken, SavedCredential,
};
use lar_domain::notifications::{NewNotification, Notifier};

use super::super::*;

pub(crate) const DISCOVERY_FAILURE: &str = "discovery-failure.fixture~";
const OLD_REFRESH: &str = "revoked-refresh.fixture";
pub(crate) const WRONG_ACCOUNT: &str = "wrong-account-bearer.fixture~";
pub(crate) const ACCESS: &str = "successful-access-token.fixture~";
pub(crate) const REFRESH: &str = "refresh-token.fixture";
pub(super) const ISSUER: &str = "https://issuer.example.com";

struct CredentialStorage(Mutex<SavedCredential>);

#[async_trait]
impl CloudflareCredentialStore for CredentialStorage {
    async fn load(&self) -> Result<SavedCredential, DomainError> {
        Ok(match &*self.0.lock().unwrap() {
            SavedCredential::None => SavedCredential::None,
            SavedCredential::ApiKey(key) => SavedCredential::ApiKey(key.clone()),
            SavedCredential::OAuth(grant) => SavedCredential::OAuth(grant.clone()),
            SavedCredential::UnreadableOAuth => SavedCredential::UnreadableOAuth,
        })
    }
    async fn save_grant(&self, grant: &OAuthGrant) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = SavedCredential::OAuth(grant.clone());
        Ok(())
    }
    async fn save_key(&self, key: &ApiToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = SavedCredential::ApiKey(key.clone());
        Ok(())
    }
    async fn clear_grant(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = SavedCredential::None;
        Ok(())
    }
    async fn clear(&self) -> Result<(), DomainError> {
        self.clear_grant().await
    }
}

pub(crate) struct Provider {
    enabled: bool,
    pub(super) exchanged: AtomicUsize,
    pub(super) revoked: AtomicUsize,
}

#[async_trait]
impl CloudflareOAuth for Provider {
    fn available(&self) -> bool {
        self.enabled
    }
    fn issuer(&self) -> &str {
        ISSUER
    }
    fn authorization_url(&self, challenge: &str, state: &str) -> String {
        format!("{ISSUER}/auth?code_challenge={challenge}&state={state}")
    }
    async fn exchange(&self, code: &str, verifier: &str) -> Result<OAuthTokens, DomainError> {
        assert_eq!(verifier.len(), 43);
        self.exchanged.fetch_add(1, Ordering::Relaxed);
        let access = match code {
            "wrong-account" => WRONG_ACCOUNT,
            "discovery-failure" => DISCOVERY_FAILURE,
            _ => ACCESS,
        };
        let (refresh, lifetime) = if code == "invalid-refresh" {
            (OLD_REFRESH, 120)
        } else {
            (REFRESH, 3600)
        };
        Ok(OAuthTokens {
            access: ApiToken::from_grant(access).unwrap(),
            refresh: (code != "missing-refresh").then(|| RefreshToken::parse(refresh).unwrap()),
            lifetime: Duration::from_secs(lifetime),
            scope: Some(match code {
                "missing-scope" => "offline_access".to_owned(),
                "no-offline-scope" => OAUTH_SCOPES.join(" ").replace(" offline_access", ""),
                _ => OAUTH_SCOPES.join(" "),
            }),
        })
    }
    async fn refresh(&self, refresh: &RefreshToken) -> Result<RefreshOutcome, DomainError> {
        if refresh.expose() == REFRESH {
            return Err(DomainError::Unavailable("test provider"));
        }
        assert_eq!(refresh.expose(), OLD_REFRESH);
        Ok(RefreshOutcome::InvalidGrant)
    }
    async fn revoke(&self, refresh: &RefreshToken) -> Result<(), DomainError> {
        assert!([REFRESH, OLD_REFRESH].contains(&refresh.expose()));
        self.revoked.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
    async fn revoke_access(&self, access: &ApiToken) -> Result<(), DomainError> {
        assert_eq!(access.expose(), ACCESS);
        self.revoked.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[derive(Default)]
struct Random(AtomicU8);
impl TokenSource for Random {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes(
            [self.0.fetch_add(1, Ordering::Relaxed); 32],
        ))
    }
}

pub(crate) struct Now;
impl Clock for Now {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(100)
    }
}
#[async_trait]
impl Notifier for Now {
    async fn notify(&self, _: NewNotification) {}
}

pub(crate) fn credentials(
    available: bool,
    saved: SavedCredential,
) -> (Arc<CredentialService>, Arc<Provider>, OAuthPending, Arc<Now>) {
    let provider = Arc::new(Provider {
        enabled: available,
        exchanged: 0.into(),
        revoked: 0.into(),
    });
    let clock = Arc::new(Now);
    let storage = Arc::new(CredentialStorage(Mutex::new(saved)));
    let (credentials, worker) =
        CredentialService::new(storage, provider.clone(), clock.clone(), clock.clone());
    tokio::spawn(worker.run());
    let pending = OAuthPending::new(clock.clone(), Arc::new(Random::default()));
    (Arc::new(credentials), provider, pending, clock)
}

pub(crate) fn state(
    credentials: CredentialService,
    provider: Arc<Provider>,
    pending: OAuthPending,
    clock: Arc<Now>,
    connect: ConnectTunnel,
) -> CloudflareOAuthState {
    CloudflareOAuthState {
        start: StartCloudflareOAuth::new(provider.clone(), pending.clone()),
        finish: FinishCloudflareOAuth::new(provider, pending, credentials.clone(), connect, clock),
        credentials,
    }
}
