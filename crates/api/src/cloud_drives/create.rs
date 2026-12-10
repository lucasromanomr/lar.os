use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_application::cloud_drives::CreatedCloudDrive;
use lar_domain::cloud_drives::{CloudDriveSpec, OAuthClient};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{CloudDriveDto, CloudDrivesState, CloudProviderDto, SignInDto, detached};
use crate::error::ApiError;

/// Body of `POST /api/v1/cloud-drives`. Its `Debug` leaves the client secret out.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateCloudDriveRequest {
    /// Folder name under `Volumes/`.
    pub name: String,
    /// Defaults to `googleDrive`.
    #[ts(optional)]
    pub provider: Option<CloudProviderDto>,
    #[ts(optional)]
    pub read_only: Option<bool>,
    /// Mount when the Lar starts; defaults to on.
    #[ts(optional)]
    pub auto_mount: Option<bool>,
    /// Your own Google OAuth client ("Desktop app" type); required for Google Drive.
    #[ts(optional)]
    pub client_id: Option<String>,
    #[ts(optional)]
    pub client_secret: Option<String>,
}

// By hand, so the client secret is never printed.
impl std::fmt::Debug for CreateCloudDriveRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateCloudDriveRequest")
            .field("name", &self.name)
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

/// Reply of `POST /api/v1/cloud-drives`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedCloudDriveDto {
    pub drive: CloudDriveDto,
    /// The sign-in to finish with `POST /{id}/authorize`; `null` when it could not start.
    pub sign_in: Option<SignInDto>,
    /// Why the sign-in could not start (for example rclone is missing).
    pub sign_in_error: Option<String>,
}

impl From<CreatedCloudDrive> for CreatedCloudDriveDto {
    fn from(c: CreatedCloudDrive) -> Self {
        let (sign_in, sign_in_error) = match c.sign_in {
            Ok(p) => (Some(p.into()), None),
            Err(e) => (None, Some(e)),
        };
        Self {
            drive: c.view.into(),
            sign_in,
            sign_in_error,
        }
    }
}

/// Saves the drive and starts its sign-in. `201` even when the sign-in
/// cannot start: the drive is kept and `signInError` says why.
pub async fn handle(
    State(state): State<CloudDrivesState>,
    Json(req): Json<CreateCloudDriveRequest>,
) -> Result<(StatusCode, Json<CreatedCloudDriveDto>), ApiError> {
    let client = OAuthClient::from_optional(req.client_id.as_deref(), req.client_secret.as_deref())?;
    let spec = CloudDriveSpec::parse(
        &req.name,
        req.provider.unwrap_or_default().into(),
        client,
        req.read_only.unwrap_or(false),
        req.auto_mount.unwrap_or(true),
    )?;
    let created = detached(async move { state.create.execute(spec).await }).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}
