//! Cloudflare OAuth grants and the boundary to the provider.

use std::fmt;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;

use crate::DomainError;
use crate::certificates::ApiToken;

/// Permissions needed for tunnel administration, DNS and renewal.
pub const OAUTH_SCOPES: &[&str] = &[
    "argotunnel.write",
    "dns.write",
    "zone.read",
    "account-settings.read",
    "offline_access",
];

/// OAuth refresh secret. Only expose it to persistence and the OAuth client.
#[derive(Clone, PartialEq, Eq)]
pub struct RefreshToken(String);

impl RefreshToken {
    /// Accepts a bounded, printable token from the provider.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        if raw.is_empty() || raw.len() > 8192 || !raw.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(DomainError::external("Cloudflare OAuth", "invalid refresh token"));
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the secret for sending or saving.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RefreshToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RefreshToken(…)")
    }
}

/// Provider response before applying the local clock and scope rules.
#[derive(Clone)]
pub struct OAuthTokens {
    /// Bearer for the Cloudflare API.
    pub access: ApiToken,
    /// Absent if the provider did not grant offline access.
    pub refresh: Option<RefreshToken>,
    /// Time the provider says the bearer can be used.
    pub lifetime: Duration,
    /// Space-separated permissions if included by the provider.
    pub scope: Option<String>,
}

impl std::fmt::Debug for OAuthTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthTokens").finish_non_exhaustive()
    }
}

/// A saved pair, including the time used to detect wall clock regressions.
#[derive(Debug, Clone)]
pub struct OAuthGrant {
    /// Bearer for tunnel and DNS operations.
    pub access: ApiToken,
    /// Latest refresh token in the rotation.
    pub refresh: RefreshToken,
    /// Provider expiry translated to the local wall clock.
    pub expires_at: SystemTime,
    /// Local wall clock when the bearer was obtained.
    pub obtained_at: SystemTime,
    /// This grant has already been marked for reconnection.
    pub reconnect_needed: bool,
}

impl OAuthGrant {
    /// Returns the usable time left, treating a backwards clock as expiry.
    pub fn remaining(&self, now: SystemTime) -> Duration {
        if now < self.obtained_at {
            return Duration::ZERO;
        }
        self.expires_at.duration_since(now).unwrap_or_default()
    }
}

/// Only an explicit invalid_grant during refresh permanently disables a grant.
#[derive(Debug)]
pub enum RefreshOutcome {
    /// A new token pair was issued.
    Rotated(OAuthTokens),
    /// Cloudflare explicitly rejected the refresh grant.
    InvalidGrant,
}

/// Cloudflare's third-party OAuth interface, independent of its tunnel and DNS APIs.
#[async_trait]
pub trait CloudflareOAuth: Send + Sync {
    /// Whether this build has a client identifier.
    fn available(&self) -> bool;
    /// Expected authorization response issuer.
    fn issuer(&self) -> &str;
    /// Builds the browser URL for a PKCE challenge and opaque state.
    fn authorization_url(&self, challenge: &str, state: &str) -> String;
    /// Exchanges a one-use code and the original verifier for tokens.
    async fn exchange(&self, code: &str, verifier: &str) -> Result<OAuthTokens, DomainError>;
    /// Rotates a refresh token.
    async fn refresh(&self, refresh: &RefreshToken) -> Result<RefreshOutcome, DomainError>;
    /// Asks Cloudflare to revoke a refresh token and its grant.
    async fn revoke(&self, refresh: &RefreshToken) -> Result<(), DomainError>;
    /// Revokes the bearer when the provider omitted the refresh token.
    async fn revoke_access(&self, access: &ApiToken) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grant_tokens_are_header_safe_and_redacted_without_relaxing_key_parsing() {
        let raw = "long.fixture~+/_=".repeat(35);
        assert!(ApiToken::parse(&raw).is_err());
        let access = ApiToken::from_grant(&raw).unwrap();
        let refresh = RefreshToken::parse(&raw).unwrap();
        assert_eq!(access.expose(), raw);
        assert_eq!(refresh.expose(), raw);
        for invalid in ["", "one two", "one\ntwo", "café", &"a".repeat(8193)] {
            assert!(ApiToken::from_grant(invalid).is_err());
            assert!(RefreshToken::parse(invalid).is_err());
        }
        let grant = OAuthGrant {
            access,
            refresh,
            obtained_at: SystemTime::UNIX_EPOCH,
            expires_at: SystemTime::UNIX_EPOCH + Duration::from_secs(3600),
            reconnect_needed: false,
        };
        assert!(!format!("{grant:?}").contains(&raw));
    }
}
