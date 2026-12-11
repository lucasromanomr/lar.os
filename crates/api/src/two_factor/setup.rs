use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::Serialize;
use ts_rs::TS;

use super::{PasswordDto, TwoFactorState};
use crate::error::ApiError;

/// Answer of `POST /api/v1/account/two-factor/setup`: the key to add to an app.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetupKeyDto {
    /// Base32, for typing the key by hand.
    pub secret: String,
    /// `otpauth://` text for the QR code.
    pub uri: String,
}

impl std::fmt::Debug for SetupKeyDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SetupKeyDto { *** }")
    }
}

/// `POST /api/v1/account/two-factor/setup`: after the password, a new pending key.
pub async fn handle(
    State(state): State<TwoFactorState>,
    Extension(user): Extension<User>,
    Json(body): Json<PasswordDto>,
) -> Result<Json<SetupKeyDto>, ApiError> {
    let key = state.begin.execute(&user, &body.password).await?;
    Ok(Json(SetupKeyDto {
        secret: key.secret,
        uri: key.uri,
    }))
}
