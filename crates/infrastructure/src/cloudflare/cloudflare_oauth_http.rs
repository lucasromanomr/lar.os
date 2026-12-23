//! Cloudflare OAuth protocol adapter. Never includes provider text in errors.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{CloudflareOAuth, OAUTH_SCOPES, OAuthTokens, RefreshOutcome, RefreshToken};
use reqwest::{Response, StatusCode, Url};
use serde::Deserialize;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const REVOKE_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_BODY: usize = 32 * 1024;

/// The protocol details of a Cloudflare OAuth client, injectable for tests.
#[derive(Debug)]
pub struct CloudflareOAuthConfig {
    /// Public client identifier. Empty disables sign-in.
    pub client_id: String,
    /// Fixed browser callback registered with the provider.
    pub redirect_uri: String,
    /// Expected issuer of the authorization response.
    pub issuer: String,
    /// Provider authorization endpoint.
    pub authorization_url: Url,
    /// Provider code exchange and refresh endpoint.
    pub token_url: Url,
    /// Provider revocation endpoint.
    pub revoke_url: Url,
}

/// HTTP adapter for a public OAuth client using authorization code and PKCE.
#[derive(Debug)]
pub struct CloudflareOAuthHttp {
    http: reqwest::Client,
    config: CloudflareOAuthConfig,
}

impl CloudflareOAuthHttp {
    /// Builds an OAuth client that never follows redirects with secret parameters.
    pub fn new(config: CloudflareOAuthConfig) -> Result<Self, DomainError> {
        crate::certificates::install_crypto_provider();
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .map_err(|_| unavailable())?;
        Ok(Self { http, config })
    }

    async fn token_request(&self, fields: &[(&str, &str)]) -> Result<Response, DomainError> {
        self.http
            .post(self.config.token_url.clone())
            .form(fields)
            .send()
            .await
            .map_err(|_| unavailable())
    }

    async fn revoke_token(&self, value: &str, hint: &str) -> Result<(), DomainError> {
        let response = self
            .http
            .post(self.config.revoke_url.clone())
            .timeout(REVOKE_TIMEOUT)
            .form(&[
                ("client_id", self.config.client_id.as_str()),
                ("token_type_hint", hint),
                ("token", value),
            ])
            .send()
            .await
            .map_err(|_| unavailable())?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(unavailable())
        }
    }
}

#[derive(Deserialize)]
struct TokenBody {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
    scope: Option<String>,
}

#[async_trait]
impl CloudflareOAuth for CloudflareOAuthHttp {
    fn available(&self) -> bool {
        !self.config.client_id.is_empty()
    }

    fn issuer(&self) -> &str {
        &self.config.issuer
    }

    fn authorization_url(&self, challenge: &str, state: &str) -> String {
        let mut url = self.config.authorization_url.clone();
        url.query_pairs_mut().extend_pairs([
            ("client_id", self.config.client_id.as_str()),
            ("redirect_uri", self.config.redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", &OAUTH_SCOPES.join(" ")),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
        ]);
        url.into()
    }

    async fn exchange(&self, code: &str, verifier: &str) -> Result<OAuthTokens, DomainError> {
        let response = self
            .token_request(&[
                ("grant_type", "authorization_code"),
                ("client_id", &self.config.client_id),
                ("redirect_uri", &self.config.redirect_uri),
                ("code", code),
                ("code_verifier", verifier),
            ])
            .await?;
        if response.status().is_client_error() && response.status() != StatusCode::TOO_MANY_REQUESTS {
            return Err(DomainError::invalid(
                "cloudflare_oauth_refused",
                "Cloudflare sign-in was refused",
            ));
        }
        tokens(response).await
    }

    async fn refresh(&self, refresh: &RefreshToken) -> Result<RefreshOutcome, DomainError> {
        let response = self
            .token_request(&[
                ("grant_type", "refresh_token"),
                ("client_id", &self.config.client_id),
                ("refresh_token", refresh.expose()),
            ])
            .await?;
        if response.status() == StatusCode::BAD_REQUEST {
            let bytes = bounded_body(response).await?;
            if serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|body| {
                body.get("error").and_then(serde_json::Value::as_str) == Some("invalid_grant")
            }) {
                return Ok(RefreshOutcome::InvalidGrant);
            }
            return Err(unavailable());
        }
        tokens(response).await.map(RefreshOutcome::Rotated)
    }

    async fn revoke(&self, refresh: &RefreshToken) -> Result<(), DomainError> {
        self.revoke_token(refresh.expose(), "refresh_token").await
    }

    async fn revoke_access(&self, access: &ApiToken) -> Result<(), DomainError> {
        self.revoke_token(access.expose(), "access_token").await
    }
}

async fn tokens(response: Response) -> Result<OAuthTokens, DomainError> {
    if !response.status().is_success() {
        return Err(unavailable());
    }
    let body: TokenBody =
        serde_json::from_slice(&bounded_body(response).await?).map_err(|_| unavailable())?;
    Ok(OAuthTokens {
        access: ApiToken::from_grant(&body.access_token)?,
        refresh: body
            .refresh_token
            .as_deref()
            .map(RefreshToken::parse)
            .transpose()?,
        lifetime: Duration::from_secs(body.expires_in),
        scope: body.scope,
    })
}

async fn bounded_body(mut response: Response) -> Result<Vec<u8>, DomainError> {
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY as u64)
    {
        return Err(unavailable());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
        if chunk.len() > MAX_BODY - body.len() {
            return Err(unavailable());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn unavailable() -> DomainError {
    DomainError::unavailable_rule(
        "cloudflare_oauth_unavailable",
        "Cloudflare sign-in is unavailable",
    )
}

#[cfg(test)]
#[path = "cloudflare_oauth_http_tests.rs"]
mod tests;
