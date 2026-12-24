use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use lar_domain::DomainError;

use super::{AuthState, AuthUserDto, CredentialsDto, cookie};
use crate::error::ApiError;

/// Headers Cloudflare adds to every request it forwards, and a visitor cannot take out.
const CLOUDFLARE_HEADERS: [&str; 2] = ["cf-connecting-ip", "cf-ray"];

/// `POST /api/v1/auth/setup`: create the administrator on first run and sign in.
/// Never through Cloudflare: a server without accounts belongs to whoever is near it,
/// not to the first visitor of a public name.
pub async fn handle(
    State(state): State<AuthState>,
    headers: HeaderMap,
    body: Result<Json<CredentialsDto>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    if CLOUDFLARE_HEADERS.iter().any(|name| headers.contains_key(*name)) {
        return Err(DomainError::forbidden_rule(
            "setup_needs_local_network",
            "the first account can only be created on the server's own network",
        )
        .into());
    }
    let Json(body) = body?;
    let signed_in = state.setup.execute(&body.username, &body.password).await?;
    Ok((
        StatusCode::CREATED,
        cookie::session(&signed_in.token, &headers),
        Json(AuthUserDto::from(signed_in.user)),
    ))
}
