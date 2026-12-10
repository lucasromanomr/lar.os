use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::auth::Username;
use lar_domain::shares::SmbPassword;
use serde::Deserialize;
use ts_rs::TS;

use super::{SharesState, run_detached};
use crate::error::ApiError;

/// Body of `PUT /api/v1/shares/users/{username}/password`.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SetSmbPasswordRequest {
    pub password: String,
}

impl std::fmt::Debug for SetSmbPasswordRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SetSmbPasswordRequest { password: *** }")
    }
}

/// `PUT /api/v1/shares/users/{username}/password`: 204. The password goes to
/// Samba only; it is never stored by LarOS, logged or sent back.
pub async fn handle(
    State(state): State<SharesState>,
    Path(username): Path<String>,
    Json(req): Json<SetSmbPasswordRequest>,
) -> Result<StatusCode, ApiError> {
    let user = Username::parse(&username)?;
    let password = SmbPassword::parse(&req.password)?;
    let set = state.set_password;
    run_detached(async move { set.execute(user, password).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
