use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use lar_application::passkeys::PasskeyAssertion;
use serde::Deserialize;
use ts_rs::TS;

use super::{PasskeysState, bytes, relying_party};
use crate::auth::{AuthUserDto, Reach, session_cookie};
use crate::error::ApiError;

/// Body of `POST /api/v1/auth/passkey`: the `navigator.credentials.get()` answer.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PasskeySignInDto {
    pub ceremony: String,
    pub credential_id: String,
    pub client_data_json: String,
    pub authenticator_data: String,
    pub signature: String,
    pub user_handle: Option<String>,
}

/// `POST /api/v1/auth/passkey`: signs in and sets the session cookie.
pub async fn handle(
    State(state): State<PasskeysState>,
    Reach(reach): Reach,
    headers: HeaderMap,
    body: Result<Json<PasskeySignInDto>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) = body?;
    let rp = relying_party(&headers)?;
    let answer = PasskeyAssertion {
        credential_id: bytes(&body.credential_id)?,
        client_data_json: bytes(&body.client_data_json)?,
        authenticator_data: bytes(&body.authenticator_data)?,
        signature: bytes(&body.signature)?,
        user_handle: body.user_handle.as_deref().map(bytes).transpose()?,
    };
    let signed_in = state.sign_in.execute(&body.ceremony, &rp, &answer, reach).await?;
    Ok((
        session_cookie(&signed_in.token, &headers),
        Json(AuthUserDto::from(signed_in.user)),
    ))
}
