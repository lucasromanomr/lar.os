use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::Deserialize;
use ts_rs::TS;

use super::list::PasskeyDto;
use super::{PasskeysState, bytes, relying_party};
use crate::error::ApiError;

/// Longest label kept for a passkey.
const MAX_NAME: usize = 64;

/// Body of `POST /api/v1/account/passkeys/register`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RegisterPasskeyDto {
    pub ceremony: String,
    pub client_data_json: String,
    pub attestation_object: String,
    /// Label for the list, such as "Safari on iPhone".
    pub name: String,
}

/// `POST /api/v1/account/passkeys/register`: `201` with the new passkey.
pub async fn handle(
    State(state): State<PasskeysState>,
    Extension(user): Extension<User>,
    headers: HeaderMap,
    Json(body): Json<RegisterPasskeyDto>,
) -> Result<(StatusCode, Json<PasskeyDto>), ApiError> {
    let rp = relying_party(&headers)?;
    let name: String = body
        .name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME)
        .collect();
    let name = if name.is_empty() {
        "Passkey".to_owned()
    } else {
        name
    };
    let passkey = state
        .finish_registration
        .execute(
            user.id,
            &body.ceremony,
            &rp,
            &bytes(&body.client_data_json)?,
            &bytes(&body.attestation_object)?,
            name,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(passkey.into())))
}
