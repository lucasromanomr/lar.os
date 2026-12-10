use axum::Json;
use axum::extract::{Path, State};
use lar_domain::cloud_drives::OAuthClient;
use serde::Deserialize;
use ts_rs::TS;

use super::{CloudDrivesState, SignInDto, detached};
use crate::error::ApiError;

/// Optional body of `POST /api/v1/cloud-drives/{id}/connect`. Its `Debug`
/// leaves the client secret out.
#[derive(Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartSignInRequest {
    /// Replaces the drive's OAuth client; both or neither. Leave out to keep it.
    #[ts(optional)]
    pub client_id: Option<String>,
    #[ts(optional)]
    pub client_secret: Option<String>,
}

// By hand, so the client secret is never printed.
impl std::fmt::Debug for StartSignInRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartSignInRequest")
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

/// Starts (again) connecting an account: to retry, or to reconnect a drive
/// whose access was revoked. Cancels any other sign-in in progress. `503`
/// when rclone is missing.
pub async fn handle(
    State(state): State<CloudDrivesState>,
    Path(id): Path<i64>,
    body: Option<Json<StartSignInRequest>>,
) -> Result<Json<SignInDto>, ApiError> {
    let req = body.map(|Json(r)| r).unwrap_or_default();
    let client = OAuthClient::from_optional(req.client_id.as_deref(), req.client_secret.as_deref())?;
    let prompt = detached(async move { state.start_sign_in.execute(id, client).await }).await?;
    Ok(Json(prompt.into()))
}
