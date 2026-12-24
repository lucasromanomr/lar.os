//! Completes Cloudflare sign-in and returns the normal Connect result.

use axum::Json;
use axum::extract::{State, rejection::JsonRejection};
use axum::http::HeaderMap;
use lar_application::cloudflare::OAuthCallback;
use lar_domain::DomainError;
use serde::Deserialize;
use ts_rs::TS;

use super::{CloudflareState, ConnectTunnelDto, connect::response};
use crate::error::ApiError;

/// Authorization result relayed by the browser.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct CloudflareOAuthFinishBody {
    /// Opaque one-use state.
    pub state: String,
    /// Authorization code when consent succeeds.
    #[ts(optional)]
    pub code: Option<String>,
    /// Provider error code when consent fails.
    #[ts(optional)]
    pub error: Option<String>,
    /// Issuer included by the provider.
    #[ts(optional)]
    pub iss: Option<String>,
}

impl std::fmt::Debug for CloudflareOAuthFinishBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareOAuthFinishBody")
            .finish_non_exhaustive()
    }
}

/// `POST /oauth/finish`. Mutations finish even when the browser disconnects.
pub(super) async fn handle(
    State(state): State<CloudflareState>,
    crate::auth::Reach(reach): crate::auth::Reach,
    headers: HeaderMap,
    body: Result<Json<CloudflareOAuthFinishBody>, JsonRejection>,
) -> Result<Json<ConnectTunnelDto>, ApiError> {
    let Json(body) = body.map_err(|_| DomainError::Invalid("invalid Cloudflare sign-in response".into()))?;
    let session = crate::auth::read_token(&headers, reach).ok_or(DomainError::Unauthorized)?;
    let callback = OAuthCallback {
        state: body.state,
        code: body.code,
        error: body.error,
        iss: body.iss,
    };
    let finish = state.oauth.finish.clone();
    let outcome = tokio::spawn(async move { finish.execute(&session, callback).await })
        .await
        .map_err(|_| DomainError::external("Cloudflare OAuth", "sign-in task failed"))??;
    response(&state, outcome).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_callback_parameters() {
        let body = CloudflareOAuthFinishBody {
            state: "fixture-state".into(),
            code: Some("fixture-code".into()),
            error: Some("fixture-error".into()),
            iss: Some("https://issuer.example.com".into()),
        };
        let callback = OAuthCallback {
            state: body.state.clone(),
            code: body.code.clone(),
            error: body.error.clone(),
            iss: body.iss.clone(),
        };
        for output in [format!("{body:?}"), format!("{callback:?}")] {
            for sensitive in [
                "fixture-state",
                "fixture-code",
                "fixture-error",
                "https://issuer.example.com",
            ] {
                assert!(!output.contains(sensitive));
            }
        }
    }
}
