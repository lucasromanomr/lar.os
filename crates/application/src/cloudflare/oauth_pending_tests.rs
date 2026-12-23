//! Session binding, consumption, expiry and the pending attempt limit.

#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

use async_trait::async_trait;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{OAuthTokens, RefreshOutcome, RefreshToken};

use super::*;

const ORIGIN: &str = "http://127.0.0.1:3000";
const WRONG: &str = "cloudflare_oauth_wrong_state";

#[derive(Default)]
struct Sources {
    seconds: AtomicU64,
    random: AtomicU8,
}

impl Clock for Sources {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.seconds.load(Relaxed))
    }
}

impl TokenSource for Sources {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([self.random.fetch_add(1, Relaxed); 32]))
    }
}

#[async_trait]
impl CloudflareOAuth for Sources {
    fn available(&self) -> bool {
        true
    }
    fn issuer(&self) -> &str {
        "https://issuer.example.com"
    }
    fn authorization_url(&self, challenge: &str, state: &str) -> String {
        format!("{challenge}:{state}")
    }
    async fn exchange(&self, _: &str, _: &str) -> Result<OAuthTokens, DomainError> {
        unreachable!()
    }
    async fn refresh(&self, _: &RefreshToken) -> Result<RefreshOutcome, DomainError> {
        unreachable!()
    }
    async fn revoke(&self, _: &RefreshToken) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn revoke_access(&self, _: &ApiToken) -> Result<(), DomainError> {
        unreachable!()
    }
}

fn begin(pending: &OAuthPending, sources: &Sources, session: &SessionToken) -> (String, String) {
    let output = pending.start(sources, session, ORIGIN).unwrap();
    let (challenge, state) = output.split_once(':').unwrap();
    (challenge.to_owned(), state.to_owned())
}

#[test]
fn state_round_trips_pkce_and_is_bound_to_the_session() {
    let sources = Arc::new(Sources::default());
    let pending = OAuthPending::new(sources.clone(), sources.clone());
    let session = SessionToken::from_bytes([100; 32]);
    let stranger = SessionToken::from_bytes([101; 32]);
    let (challenge, state) = begin(&pending, &sources, &session);
    assert_eq!(decode_state(&state), Some(([0; 32], ORIGIN.to_owned())));
    assert_eq!(pending.take(&stranger, &state).unwrap_err().code(), Some(WRONG));
    let verifier = pending.take(&session, &state).unwrap();
    assert_eq!(URL_SAFE_NO_PAD.decode(&verifier).unwrap(), [1; 32]);
    assert_eq!(
        challenge,
        URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
    );
    assert_eq!(pending.take(&session, &state).unwrap_err().code(), Some(WRONG));
}

#[test]
fn expires_and_consumes_attempts() {
    let sources = Arc::new(Sources::default());
    let pending = OAuthPending::new(sources.clone(), sources.clone());
    let session = SessionToken::from_bytes([100; 32]);
    let (_, state) = begin(&pending, &sources, &session);
    sources.seconds.store(600, Relaxed);
    assert_eq!(
        pending.take(&session, &state).unwrap_err().code(),
        Some("cloudflare_oauth_expired")
    );
    assert_eq!(pending.take(&session, &state).unwrap_err().code(), Some(WRONG));

    let (_, state) = begin(&pending, &sources, &session);
    let (nonce, _) = decode_state(&state).unwrap();
    let altered = encode_state(&nonce, "https://different.example.com");
    assert_eq!(pending.take(&session, &altered).unwrap_err().code(), Some(WRONG));
    assert_eq!(pending.take(&session, &state).unwrap_err().code(), Some(WRONG));
}

#[test]
fn evicts_the_oldest_and_rejects_malformed_state() {
    let sources = Arc::new(Sources::default());
    let pending = OAuthPending::new(sources.clone(), sources.clone());
    let session = SessionToken::from_bytes([100; 32]);
    let attempts: Vec<_> = (0..=MAX_PENDING)
        .map(|_| begin(&pending, &sources, &session).1)
        .collect();
    for state in ["invalid%base64", &attempts[0], &URL_SAFE_NO_PAD.encode([2; 55])] {
        assert_eq!(pending.take(&session, state).unwrap_err().code(), Some(WRONG));
    }
    assert!(pending.take(&session, &attempts[1]).is_ok());
    assert!(pending.take(&session, &attempts[MAX_PENDING]).is_ok());
}
