use axum::extract::State;
use axum::http::HeaderMap;
use axum::{Extension, Json};
use lar_domain::auth::User;
use lar_domain::passkeys::ALGORITHMS;
use serde::Serialize;
use ts_rs::TS;

use super::{PasskeysState, relying_party, text};
use crate::error::ApiError;

/// Answer of `POST /api/v1/account/passkeys/register/options`: what the page passes to
/// `navigator.credentials.create()` (binary fields in base64url).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RegistrationOptionsDto {
    /// Sent back with the answer.
    pub ceremony: String,
    pub challenge: String,
    pub rp_id: String,
    pub user_id: String,
    pub user_name: String,
    /// Credential ids already registered on this name.
    pub exclude: Vec<String>,
    /// COSE algorithm ids, best first.
    #[ts(type = "Array<number>")]
    pub algorithms: Vec<i64>,
}

/// `POST /api/v1/account/passkeys/register/options`: starts adding a passkey on this name.
pub async fn handle(
    State(state): State<PasskeysState>,
    Extension(user): Extension<User>,
    headers: HeaderMap,
) -> Result<Json<RegistrationOptionsDto>, ApiError> {
    let rp = relying_party(&headers)?;
    let options = state.begin_registration.execute(&user, rp).await?;
    Ok(Json(RegistrationOptionsDto {
        ceremony: options.ceremony,
        challenge: text(&options.challenge),
        rp_id: options.rp_id,
        user_id: text(&options.user_handle),
        user_name: options.user_name,
        exclude: options.exclude.iter().map(|id| text(id)).collect(),
        algorithms: ALGORITHMS.to_vec(),
    }))
}
