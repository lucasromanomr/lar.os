//! Starts Cloudflare sign-in from the browser's own origin.

use axum::Json;
use axum::extract::{State, rejection::JsonRejection};
use axum::http::{HeaderMap, header, uri::Authority};
use axum::response::{IntoResponse, Response};
use lar_domain::DomainError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::CloudflareState;
use crate::error::ApiError;

/// Origin of the LarOS page that started sign-in.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudflareOAuthStartBody {
    /// Exact origin to return to after consent.
    pub return_to: String,
}

impl std::fmt::Debug for CloudflareOAuthStartBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareOAuthStartBody").finish_non_exhaustive()
    }
}

/// Cloudflare authorization URL for the browser to open.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudflareOAuthStartDto {
    /// Authorization destination with the PKCE challenge and one-use state.
    pub authorization_url: String,
}

impl std::fmt::Debug for CloudflareOAuthStartDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareOAuthStartDto").finish_non_exhaustive()
    }
}

/// `POST /oauth/start`. The authorization URL is the only response containing state.
pub(super) async fn handle(
    State(state): State<CloudflareState>,
    crate::auth::Reach(reach): crate::auth::Reach,
    headers: HeaderMap,
    body: Result<Json<CloudflareOAuthStartBody>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(body) = body.map_err(|_| DomainError::Invalid("invalid Cloudflare sign-in request".into()))?;
    check_origin(&headers, &body.return_to)?;
    let session = crate::auth::read_token(&headers, reach).ok_or(DomainError::Unauthorized)?;
    let authorization_url = state.oauth.start.execute(&session, &body.return_to)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(CloudflareOAuthStartDto { authorization_url }),
    )
        .into_response())
}

fn check_origin(headers: &HeaderMap, return_to: &str) -> Result<(), DomainError> {
    let mut origins = headers.get_all(header::ORIGIN).iter();
    let origin = origins
        .next()
        .and_then(|value| value.to_str().ok())
        .ok_or(DomainError::Forbidden)?;
    if origins.next().is_some() || origin != return_to || !crate::terminal::same_origin::allowed(headers) {
        return Err(DomainError::Forbidden);
    }
    let authority = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"));
    let valid = authority.is_some_and(|value| {
        !value.contains('@')
            && value.parse::<Authority>().is_ok_and(|a| {
                !a.host().is_empty() && (a.host().len() == value.len() || a.port_u16().is_some())
            })
    });
    if !valid {
        return Err(DomainError::Forbidden);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn validates_exact_origin_and_port() {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static("home.example.com:3000"));
        assert!(check_origin(&headers, "http://home.example.com:3000").is_err());
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://home.example.com:3000"),
        );
        assert!(check_origin(&headers, "http://home.example.com:3000").is_ok());
        for target in [
            "https://home.example.com:3000",
            "http://home.example.com:3000/",
            "http://home.example.com:3001",
        ] {
            assert!(check_origin(&headers, target).is_err());
        }
        headers.append(
            header::ORIGIN,
            HeaderValue::from_static("http://home.example.com:3000"),
        );
        assert!(check_origin(&headers, "http://home.example.com:3000").is_err());
    }
}
