//! `/api/v1/cloud-drives`: online storage (Google Drive) mounted under
//! `Volumes/` with rclone.
//!
//! Tokens and client secrets are accepted while connecting but never sent
//! back; nothing in a reply can reveal them.

mod authorize;
mod create;
mod delete;
mod list;
mod mount;
mod start_sign_in;
mod unmount;
mod update;

use axum::Router;
use axum::routing::{get, patch, post};
use lar_application::cloud_drives::{
    CloudDriveView, CreateCloudDrive, DeleteCloudDrive, FinishSignIn, ListCloudDrives, MountCloudDrive,
    StartSignIn, UnmountCloudDrive, UpdateCloudDrive,
};
use lar_domain::DomainError;
use lar_domain::cloud_drives::{AuthorizationPrompt, CloudDriveStatus, CloudProvider};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use authorize::AuthorizeCloudDriveRequest;
pub use create::{CreateCloudDriveRequest, CreatedCloudDriveDto};
pub use list::CloudDriveListDto;
pub use start_sign_in::StartSignInRequest;
pub use update::UpdateCloudDriveRequest;

/// Use cases of the cloud drives feature.
#[derive(Debug, Clone)]
pub struct CloudDrivesState {
    pub list: ListCloudDrives,
    pub create: CreateCloudDrive,
    pub start_sign_in: StartSignIn,
    pub finish_sign_in: FinishSignIn,
    pub update: UpdateCloudDrive,
    pub delete: DeleteCloudDrive,
    pub mount: MountCloudDrive,
    pub unmount: UnmountCloudDrive,
}

/// Routes under `/api/v1/cloud-drives`.
pub fn routes(state: CloudDrivesState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/{id}", patch(update::handle).delete(delete::handle))
        .route("/{id}/connect", post(start_sign_in::handle))
        .route("/{id}/authorize", post(authorize::handle))
        .route("/{id}/mount", post(mount::handle))
        .route("/{id}/unmount", post(unmount::handle))
        .with_state(state)
}

/// `?force=true` on unmount and delete: detach a busy drive lazily.
#[derive(Debug, Default, Deserialize)]
struct ForceQuery {
    #[serde(default)]
    force: bool,
}

/// Runs a use case that changes the system in its own task, so a client
/// that hangs up cannot cancel it halfway (between starting rclone and
/// recording it, or with a sign-in taken but its token not saved).
async fn detached<T, F>(work: F) -> Result<T, DomainError>
where
    T: Send + 'static,
    F: Future<Output = Result<T, DomainError>> + Send + 'static,
{
    tokio::spawn(work)
        .await
        .map_err(|e| DomainError::external("cloud drive task", e))?
}

/// Which online storage.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CloudProviderDto {
    #[default]
    GoogleDrive,
}

impl From<CloudProvider> for CloudProviderDto {
    fn from(p: CloudProvider) -> Self {
        match p {
            CloudProvider::GoogleDrive => Self::GoogleDrive,
        }
    }
}

impl From<CloudProviderDto> for CloudProvider {
    fn from(p: CloudProviderDto) -> Self {
        match p {
            CloudProviderDto::GoogleDrive => Self::GoogleDrive,
        }
    }
}

/// How a drive is doing.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CloudDriveStateDto {
    /// No account connected yet: finish the sign-in.
    NotConnected,
    /// Account connected, not mounted.
    Connected,
    /// rclone is starting, or restarting after a crash.
    Mounting,
    Mounted,
    /// The last attempt failed; see `error`.
    Error,
    /// `rclone` or `fuse3` is missing; see `missingPackages`.
    HelperMissing,
}

/// One cloud drive. Never carries the token or a client secret.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudDriveDto {
    #[ts(type = "number")]
    pub id: i64,
    /// Folder name under `Volumes/`.
    pub name: String,
    pub provider: CloudProviderDto,
    /// The user's OAuth client id (never its secret).
    pub client_id: Option<String>,
    pub read_only: bool,
    pub auto_mount: bool,
    pub state: CloudDriveStateDto,
    /// Where it is mounted, while mounted.
    pub mount_point: Option<String>,
    /// Why the last attempt failed, when `state` is `error`.
    pub error: Option<String>,
    /// Packages to install, when `state` is `helperMissing`.
    pub missing_packages: Vec<String>,
}

impl From<CloudDriveView> for CloudDriveDto {
    fn from(v: CloudDriveView) -> Self {
        let (state, mount_point, error, missing_packages) = match v.status {
            CloudDriveStatus::Mounted(at) => (
                CloudDriveStateDto::Mounted,
                Some(at.to_string_lossy().into_owned()),
                None,
                vec![],
            ),
            CloudDriveStatus::HelperMissing(p) => (
                CloudDriveStateDto::HelperMissing,
                None,
                None,
                p.into_iter().map(str::to_owned).collect(),
            ),
            CloudDriveStatus::NotConnected => (CloudDriveStateDto::NotConnected, None, None, vec![]),
            CloudDriveStatus::Mounting => (CloudDriveStateDto::Mounting, None, None, vec![]),
            CloudDriveStatus::Failed(e) => (CloudDriveStateDto::Error, None, Some(e), vec![]),
            CloudDriveStatus::Connected => (CloudDriveStateDto::Connected, None, None, vec![]),
        };
        let spec = v.drive.spec;
        Self {
            id: v.drive.id,
            name: spec.name.as_str().to_owned(),
            provider: spec.provider.into(),
            client_id: spec.client.as_ref().map(|c| c.id().to_owned()),
            read_only: spec.read_only,
            auto_mount: spec.auto_mount,
            state,
            mount_point,
            error,
            missing_packages,
        }
    }
}

/// What the user opens to sign in.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SignInDto {
    /// The provider's sign-in page; open it in a new tab.
    pub auth_url: String,
    /// The sign-in is abandoned after this many seconds.
    #[ts(type = "number")]
    pub expires_in_seconds: u64,
}

impl From<AuthorizationPrompt> for SignInDto {
    fn from(p: AuthorizationPrompt) -> Self {
        Self {
            auth_url: p.auth_url,
            expires_in_seconds: p.expires_in.as_secs(),
        }
    }
}
