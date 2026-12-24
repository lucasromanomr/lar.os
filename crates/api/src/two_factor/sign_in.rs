use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::TwoFactorState;
use crate::auth::{AuthUserDto, Reach, session_cookie};
use crate::error::ApiError;

/// Answer of `POST /api/v1/auth/login` when the user turned two-factor on: no session yet.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SecondFactorChallengeDto {
    /// Sent back with the code to `POST /api/v1/auth/two-factor`; lasts five minutes.
    pub challenge: String,
}

impl std::fmt::Debug for SecondFactorChallengeDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecondFactorChallengeDto { *** }")
    }
}

/// Answer of `POST /api/v1/auth/login`: the user, or a challenge when a code is needed.
#[derive(Debug, Serialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum LoginReplyDto {
    SignedIn(AuthUserDto),
    SecondFactor(SecondFactorChallengeDto),
}

/// Body of `POST /api/v1/auth/two-factor`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SecondFactorDto {
    pub challenge: String,
    /// Six digits from the app, or a recovery code.
    pub code: String,
}

impl std::fmt::Debug for SecondFactorDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecondFactorDto { *** }")
    }
}

/// `POST /api/v1/auth/two-factor`: the code after the password; sets the session cookie.
pub async fn handle(
    State(state): State<TwoFactorState>,
    Reach(reach): Reach,
    headers: HeaderMap,
    body: Result<Json<SecondFactorDto>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) = body?;
    let signed_in = state.finish.execute(&body.challenge, &body.code, reach).await?;
    Ok((
        session_cookie(&signed_in.token, &headers),
        Json(AuthUserDto::from(signed_in.user)),
    ))
}
