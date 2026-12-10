//! Routes under `/api/v1/shares`: SMB shares of the files root and the Time
//! Machine destination.

mod create;
mod delete;
mod get_time_machine;
mod list;
mod set_password;
mod set_time_machine;
mod setup;
mod update;

use std::future::Future;

use axum::Router;
use axum::routing::{get, patch, post, put};
use lar_application::shares::{
    CreateShare, DeleteShare, GetTimeMachine, ListShares, SetSmbPassword, SetTimeMachine, SetUpSamba,
    UpdateShare,
};
use lar_domain::DomainError;
use lar_domain::auth::Username;
use lar_domain::shares::{SambaStatus, Share, TimeMachine};
use serde::Serialize;
use ts_rs::TS;

use crate::error::ApiError;

pub use create::CreateShareRequest;
pub use set_password::SetSmbPasswordRequest;
pub use set_time_machine::SetTimeMachineRequest;
pub use setup::SambaSetupDto;
pub use update::UpdateShareRequest;

/// Use cases of the shares feature.
#[derive(Debug, Clone)]
pub struct SharesState {
    pub list: ListShares,
    pub create: CreateShare,
    pub update: UpdateShare,
    pub delete: DeleteShare,
    pub set_password: SetSmbPassword,
    pub get_time_machine: GetTimeMachine,
    pub set_time_machine: SetTimeMachine,
    /// Adds the `include =` line to `smb.conf` on request.
    pub setup: SetUpSamba,
}

/// Routes under `/api/v1/shares`.
pub fn routes(state: SharesState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/{id}", patch(update::handle).delete(delete::handle))
        .route("/setup", post(setup::handle))
        .route("/users/{username}/password", put(set_password::handle))
        .route(
            "/time-machine",
            get(get_time_machine::handle).put(set_time_machine::handle),
        )
        .with_state(state)
}

/// Runs a change to the end even if the client goes away, so saving, writing
/// Samba's file and reloading are never cut in half by a dropped request.
async fn run_detached<T, F>(change: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: Future<Output = Result<T, DomainError>> + Send + 'static,
{
    Ok(tokio::spawn(change)
        .await
        .map_err(|e| DomainError::external("shares change", e))??)
}

/// Parses a list of usernames; the first bad one fails the request.
fn parse_users(raw: &[String]) -> Result<Vec<Username>, DomainError> {
    raw.iter().map(|u| Username::parse(u)).collect()
}

/// One share.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShareDto {
    #[ts(type = "number")]
    pub id: i64,
    /// Name seen on the network: `\\server\name`.
    pub name: String,
    /// Folder shared, relative to the files root (`""` is the root itself).
    pub path: String,
    pub read_only: bool,
    /// Anyone on the network may read without a password.
    pub guest_access: bool,
    /// LarOS users allowed to sign in.
    pub users: Vec<String>,
}

impl From<Share> for ShareDto {
    fn from(share: Share) -> Self {
        let spec = share.spec;
        Self {
            id: share.id.0,
            name: spec.name().to_string(),
            path: spec.path().to_string(),
            read_only: spec.read_only(),
            guest_access: spec.guest_access(),
            users: spec.users().iter().map(ToString::to_string).collect(),
        }
    }
}

/// Samba on this machine.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SambaStatusDto {
    pub installed: bool,
    pub running: bool,
    /// `smb.conf` lacks `include = <configPath>` in its `[global]` section:
    /// shares are saved but not served until `POST /api/v1/shares/setup` (or
    /// the start-up sync outside trial mode) adds it.
    pub needs_include: bool,
    /// LarOS's include file.
    pub config_path: String,
}

impl SambaStatusDto {
    fn new(status: SambaStatus, config_path: String) -> Self {
        Self {
            installed: status.installed,
            running: status.running,
            needs_include: status.needs_include,
            config_path,
        }
    }
}

/// `GET /api/v1/shares`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharesOverviewDto {
    pub shares: Vec<ShareDto>,
    pub status: SambaStatusDto,
}

/// The Time Machine destination.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TimeMachineDto {
    pub enabled: bool,
    pub name: String,
    /// Folder holding the backups, relative to the files root.
    pub path: String,
    /// Most space the backups may take, in GB; `null` is no limit.
    pub quota_gb: Option<u32>,
    pub users: Vec<String>,
}

impl From<TimeMachine> for TimeMachineDto {
    fn from(tm: TimeMachine) -> Self {
        Self {
            enabled: tm.enabled(),
            name: tm.name().to_string(),
            path: tm.path().to_string(),
            quota_gb: tm.quota_gb(),
            users: tm.users().iter().map(ToString::to_string).collect(),
        }
    }
}
