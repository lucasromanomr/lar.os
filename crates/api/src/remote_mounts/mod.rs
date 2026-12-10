//! `/api/v1/remote-mounts`: SMB and NFS shares mounted under `Volumes/`.
//!
//! Passwords are accepted on create and update but never sent back; the
//! list only says whether one is stored (`hasPassword`).

mod create;
mod delete;
mod discover;
mod list;
mod mount;
mod unmount;
mod update;

use axum::Router;
use axum::routing::{get, patch, post};
use lar_application::remote_mounts::{
    CreateRemoteMount, DeleteRemoteMount, DiscoverShares, ListRemoteMounts, MountRemote, RemoteMountView,
    UnmountRemote, UpdateRemoteMount,
};
use lar_domain::DomainError;
use lar_domain::remote_mounts::{MountStatus, Protocol, ShareKind};
use serde::{Deserialize, Serialize};
use tokio_util::task::TaskTracker;
use ts_rs::TS;

pub use create::CreateRemoteMountRequest;
pub use discover::{DiscoverSharesRequest, DiscoveredSharesDto};
pub use list::RemoteMountListDto;
pub use update::UpdateRemoteMountRequest;

/// Use cases of the remote mounts feature.
#[derive(Debug, Clone)]
pub struct RemoteMountsState {
    pub list: ListRemoteMounts,
    pub create: CreateRemoteMount,
    pub update: UpdateRemoteMount,
    pub delete: DeleteRemoteMount,
    pub mount: MountRemote,
    pub unmount: UnmountRemote,
    pub discover: DiscoverShares,
    /// Every detached mount task, so shutdown can wait for them to finish.
    pub tasks: TaskTracker,
}

/// Routes under `/api/v1/remote-mounts`.
pub fn routes(state: RemoteMountsState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/discover", post(discover::handle))
        .route("/{id}", patch(update::handle).delete(delete::handle))
        .route("/{id}/mount", post(mount::handle))
        .route("/{id}/unmount", post(unmount::handle))
        .with_state(state)
}

/// `?force=true` on unmount and delete: detach a busy or dead share lazily.
#[derive(Debug, Default, Deserialize)]
struct ForceQuery {
    #[serde(default)]
    force: bool,
}

/// Runs a use case that changes the mount table in its own task, so a client
/// that hangs up cannot cancel it halfway (between `mount` and recording
/// where it went, or while the lock is held). The task is tracked by `tasks`,
/// which the server waits on before it stops.
async fn detached<T, F>(tasks: TaskTracker, work: F) -> Result<T, DomainError>
where
    T: Send + 'static,
    F: Future<Output = Result<T, DomainError>> + Send + 'static,
{
    tasks
        .spawn(work)
        .await
        .map_err(|e| DomainError::external("remote mount task", e))?
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ShareKindDto {
    Smb,
    Nfs,
}

impl From<ShareKind> for ShareKindDto {
    fn from(k: ShareKind) -> Self {
        match k {
            ShareKind::Smb => Self::Smb,
            ShareKind::Nfs => Self::Nfs,
        }
    }
}

impl From<ShareKindDto> for ShareKind {
    fn from(k: ShareKindDto) -> Self {
        match k {
            ShareKindDto::Smb => Self::Smb,
            ShareKindDto::Nfs => Self::Nfs,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MountStateDto {
    Mounted,
    Unmounted,
    /// The last attempt failed; see `error`.
    Error,
    /// The mount helper is not installed; see `missingPackage`.
    HelperMissing,
}

/// One remote mount. Never carries the password.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteMountDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub kind: ShareKindDto,
    pub host: String,
    pub share: String,
    /// SMB login; `null` means guest (and always for NFS).
    pub username: Option<String>,
    pub has_password: bool,
    pub version: Option<String>,
    pub read_only: bool,
    pub auto_mount: bool,
    pub state: MountStateDto,
    /// Where it is mounted, while mounted.
    pub mount_point: Option<String>,
    /// Why the last attempt failed, when `state` is `error`.
    pub error: Option<String>,
    /// Package to install (`cifs-utils`, `nfs-common`), when `state` is `helperMissing`.
    pub missing_package: Option<String>,
}

impl From<RemoteMountView> for RemoteMountDto {
    fn from(v: RemoteMountView) -> Self {
        let spec = v.mount.spec;
        let (username, has_password, version) = match &spec.protocol {
            Protocol::Smb { login, version } => (
                login.as_ref().map(|l| l.username.as_str().to_owned()),
                login.as_ref().is_some_and(|l| !l.password.expose().is_empty()),
                version.map(|v| v.as_str().to_owned()),
            ),
            Protocol::Nfs { version } => (None, false, version.map(|v| v.as_str().to_owned())),
        };
        let (state, mount_point, error, missing_package) = match v.status {
            MountStatus::Mounted(at) => (
                MountStateDto::Mounted,
                Some(at.to_string_lossy().into_owned()),
                None,
                None,
            ),
            MountStatus::Unmounted => (MountStateDto::Unmounted, None, None, None),
            MountStatus::Failed(e) => (MountStateDto::Error, None, Some(e), None),
            MountStatus::HelperMissing(k) => (
                MountStateDto::HelperMissing,
                None,
                None,
                Some(k.helper_package().to_owned()),
            ),
        };
        Self {
            id: v.mount.id,
            name: spec.name.as_str().to_owned(),
            kind: spec.kind().into(),
            host: spec.host.as_str().to_owned(),
            share: spec.share.as_str().to_owned(),
            username,
            has_password,
            version,
            read_only: spec.read_only,
            auto_mount: spec.auto_mount,
            state,
            mount_point,
            error,
            missing_package,
        }
    }
}
