//! Bounded, session-bound PKCE attempts kept only in memory.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionToken, TokenSource};
use lar_domain::cloudflare::CloudflareOAuth;
use sha2::{Digest, Sha256};

const VERSION: u8 = 1;
const MAX_ORIGIN: usize = 200;
const MAX_PENDING: usize = 16;
const TTL: Duration = Duration::from_secs(10 * 60);

struct Pending {
    nonce: [u8; 32],
    session_hash: [u8; 32],
    verifier: String,
    return_to: String,
    created_at: SystemTime,
}

/// Shared storage for the OAuth start and finish use cases.
#[derive(Clone)]
pub struct OAuthPending {
    attempts: Arc<Mutex<VecDeque<Pending>>>,
    clock: Arc<dyn Clock>,
    random: Arc<dyn TokenSource>,
}

impl std::fmt::Debug for OAuthPending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthPending").finish_non_exhaustive()
    }
}

impl OAuthPending {
    /// Uses the server's clock and cryptographic random source.
    pub fn new(clock: Arc<dyn Clock>, random: Arc<dyn TokenSource>) -> Self {
        Self {
            attempts: Arc::default(),
            clock,
            random,
        }
    }

    pub(super) fn start(
        &self,
        oauth: &dyn CloudflareOAuth,
        session: &SessionToken,
        return_to: &str,
    ) -> Result<String, DomainError> {
        if !oauth.available() {
            return Err(unavailable());
        }
        if return_to.is_empty() || return_to.len() > MAX_ORIGIN {
            return Err(wrong_state());
        }
        let nonce = *self.random.new_token()?.as_bytes();
        let verifier = URL_SAFE_NO_PAD.encode(self.random.new_token()?.as_bytes());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = encode_state(&nonce, return_to);
        let now = self.clock.now();
        let mut attempts = self.attempts.lock().map_err(|_| unavailable())?;
        attempts.retain(|attempt| !expired(attempt, now));
        if attempts.len() == MAX_PENDING {
            attempts.pop_front();
        }
        attempts.push_back(Pending {
            nonce,
            session_hash: session_hash(session),
            verifier,
            return_to: return_to.to_owned(),
            created_at: now,
        });
        Ok(oauth.authorization_url(&challenge, &state))
    }

    pub(super) fn take(&self, session: &SessionToken, state: &str) -> Result<String, DomainError> {
        let (nonce, return_to) = decode_state(state).ok_or_else(wrong_state)?;
        let mut attempts = self.attempts.lock().map_err(|_| unavailable())?;
        let i = attempts
            .iter()
            .position(|attempt| attempt.nonce == nonce)
            .ok_or_else(wrong_state)?;
        if attempts[i].session_hash != session_hash(session) {
            return Err(wrong_state());
        }
        let attempt = attempts.remove(i).ok_or_else(wrong_state)?;
        if expired(&attempt, self.clock.now()) {
            return Err(DomainError::invalid(
                "cloudflare_oauth_expired",
                "Cloudflare sign-in expired",
            ));
        }
        if attempt.return_to != return_to {
            return Err(wrong_state());
        }
        Ok(attempt.verifier)
    }
}

fn expired(attempt: &Pending, now: SystemTime) -> bool {
    now.duration_since(attempt.created_at)
        .map_or(true, |age| age >= TTL)
}

fn session_hash(session: &SessionToken) -> [u8; 32] {
    Sha256::digest(session.as_bytes()).into()
}

fn encode_state(nonce: &[u8; 32], return_to: &str) -> String {
    let mut bytes = Vec::with_capacity(33 + return_to.len());
    bytes.push(VERSION);
    bytes.extend_from_slice(nonce);
    bytes.extend_from_slice(return_to.as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

fn decode_state(state: &str) -> Option<([u8; 32], String)> {
    if state.len() > (33 + MAX_ORIGIN) * 4 / 3 + 1 {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(state).ok()?;
    let (prefix, origin) = bytes.split_at_checked(33)?;
    if prefix[0] != VERSION || origin.is_empty() || origin.len() > MAX_ORIGIN {
        return None;
    }
    Some((
        prefix[1..].try_into().ok()?,
        std::str::from_utf8(origin).ok()?.to_owned(),
    ))
}

pub(super) fn unavailable() -> DomainError {
    DomainError::unavailable_rule(
        "cloudflare_oauth_unavailable",
        "Cloudflare sign-in is unavailable",
    )
}

fn wrong_state() -> DomainError {
    DomainError::invalid(
        "cloudflare_oauth_wrong_state",
        "Cloudflare sign-in state is invalid",
    )
}

#[cfg(test)]
#[path = "oauth_pending_tests.rs"]
mod tests;
