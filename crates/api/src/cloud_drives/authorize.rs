use axum::Json;
use axum::extract::{Path, State};
use lar_application::cloud_drives::SignInAnswer;
use lar_domain::DomainError;
use lar_domain::cloud_drives::{OAuthClient, OAuthToken};
use serde::Deserialize;
use ts_rs::TS;

use super::{CloudDriveDto, CloudDrivesState, detached};
use crate::error::ApiError;

/// Body of `POST /api/v1/cloud-drives/{id}/authorize`: exactly one of
/// `redirectUrl` or `token`. Its `Debug` prints none of the values.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuthorizeCloudDriveRequest {
    /// The address the browser shows after the sign-in
    /// (`http://127.0.0.1:53682/?state=...&code=...`).
    #[ts(optional)]
    pub redirect_url: Option<String>,
    /// Instead: what `rclone authorize "drive"` printed on another computer.
    #[ts(optional)]
    pub token: Option<String>,
    /// With `token` only: the OAuth client it was made with, when it is not
    /// the one saved with the drive (it replaces the saved one).
    #[ts(optional)]
    pub client_id: Option<String>,
    #[ts(optional)]
    pub client_secret: Option<String>,
}

// By hand: every field here is a secret or leads to one.
impl std::fmt::Debug for AuthorizeCloudDriveRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthorizeCloudDriveRequest")
            .finish_non_exhaustive()
    }
}

/// Finishes connecting the account, saves the token and mounts the drive.
/// `400` for an address or token that does not fit (or Google refusing the
/// code), `409` when no sign-in waits for this drive. A failed mount is a
/// `200` whose `state` says why.
pub async fn handle(
    State(state): State<CloudDrivesState>,
    Path(id): Path<i64>,
    Json(req): Json<AuthorizeCloudDriveRequest>,
) -> Result<Json<CloudDriveDto>, ApiError> {
    let answer = match (req.redirect_url, req.token) {
        (Some(url), None) => SignInAnswer::RedirectUrl(url),
        (None, Some(token)) => SignInAnswer::Token {
            token: OAuthToken::parse(&token)?,
            client: OAuthClient::from_optional(req.client_id.as_deref(), req.client_secret.as_deref())?,
        },
        _ => {
            return Err(DomainError::Invalid("send either redirectUrl or token".into()).into());
        }
    };
    let view = detached(async move { state.finish_sign_in.execute(id, answer).await }).await?;
    Ok(Json(view.into()))
}
