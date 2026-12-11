use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::Serialize;
use ts_rs::TS;

use super::{PasskeysState, relying_party, text};
use crate::error::ApiError;

/// Answer of `POST /api/v1/auth/passkey/options`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PasskeySignInOptionsDto {
    pub ceremony: String,
    pub challenge: String,
    pub rp_id: String,
}

/// `POST /api/v1/auth/passkey/options`: a challenge for `navigator.credentials.get()`.
pub async fn handle(
    State(state): State<PasskeysState>,
    headers: HeaderMap,
) -> Result<Json<PasskeySignInOptionsDto>, ApiError> {
    let options = state.begin_sign_in.execute(relying_party(&headers)?)?;
    Ok(Json(PasskeySignInOptionsDto {
        ceremony: options.ceremony,
        challenge: text(&options.challenge),
        rp_id: options.rp_id,
    }))
}
