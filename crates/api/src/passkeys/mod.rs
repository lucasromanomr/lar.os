//! Routes of passkeys:
//! - [`routes`] under `/api/v1/account/passkeys`: one's own list, adding and removing;
//! - [`public_routes`] under `/api/v1/auth/passkey`: signing in, before any session exists.
//!
//! Binary WebAuthn fields travel as unpadded base64url, as browsers' `toJSON()` writes them.

mod delete;
mod list;
mod register;
mod register_options;
mod sign_in;
mod sign_in_options;

use axum::Router;
use axum::http::{HeaderMap, header};
use axum::routing::{delete as delete_route, get, post};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_application::passkeys::{
    BeginPasskeySignIn, BeginRegistration, DeletePasskey, FinishRegistration, ListPasskeys, PasskeySignIn,
};
use lar_domain::DomainError;
use lar_domain::passkeys::RelyingParty;

use crate::error::ApiError;

/// Where [`routes`] are mounted.
pub const ACCOUNT_PREFIX: &str = "/api/v1/account/passkeys";
/// Where [`public_routes`] are mounted.
pub const PUBLIC_PREFIX: &str = "/api/v1/auth/passkey";

/// Use cases of passkeys.
#[derive(Debug, Clone)]
pub struct PasskeysState {
    pub list: ListPasskeys,
    pub delete: DeletePasskey,
    pub begin_registration: BeginRegistration,
    pub finish_registration: FinishRegistration,
    pub begin_sign_in: BeginPasskeySignIn,
    pub sign_in: PasskeySignIn,
}

/// One's own passkeys; needs a session.
pub fn routes(state: PasskeysState) -> Router {
    Router::new()
        .route("/", get(list::handle))
        .route("/{id}", delete_route(delete::handle))
        .route("/register/options", post(register_options::handle))
        .route("/register", post(register::handle))
        .with_state(state)
}

/// Signing in with a passkey; no session yet.
pub fn public_routes(state: PasskeysState) -> Router {
    Router::new()
        .route("/options", post(sign_in_options::handle))
        .route("/", post(sign_in::handle))
        .with_state(state)
}

/// The name passkeys are bound to: the page's `Origin`, which must be this host.
pub(crate) fn relying_party(headers: &HeaderMap) -> Result<RelyingParty, ApiError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| DomainError::Invalid("missing Origin header".into()))?;
    let rp = RelyingParty::from_origin(origin)?;
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    // IP addresses (with their colons) never get here: `from_origin` refuses them.
    let host_name = host.split(':').next().unwrap_or_default();
    if !host.is_empty() && !host_name.eq_ignore_ascii_case(&rp.id) {
        return Err(DomainError::Invalid("Origin is not this host".into()).into());
    }
    Ok(rp)
}

/// Decodes a base64url field.
pub(crate) fn bytes(text: &str) -> Result<Vec<u8>, ApiError> {
    URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .map_err(|_| DomainError::Invalid("bad base64url".into()).into())
}

/// Encodes bytes as base64url.
pub(crate) fn text(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}
