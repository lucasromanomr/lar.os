mod app;
mod container_logs;
mod control_app;
mod control_container;
mod follow_logs;
mod install;
mod install_status;
mod list_apps;
mod list_containers;
mod stream_status;
mod uninstall;
mod update;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::apps::{
    ControlApp, ControlContainer, FollowContainerLogs, GetContainerLogs, GetInstallStatus, InstallApp,
    ListContainers, ListInstalledApps, UninstallApp, UpdateApp,
};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub use app::{
    AppStatusDto, ContainerDto, ContainerStateDto, InstallStatusDto, InstalledAppDto, PortDto, RunStateDto,
};
pub use container_logs::LogsDto;
pub use install::InstallRequest;

/// Use cases of the apps feature.
#[derive(Debug, Clone)]
pub struct AppsState {
    pub list: ListInstalledApps,
    pub list_containers: ListContainers,
    pub control_app: ControlApp,
    pub control_container: ControlContainer,
    pub logs: GetContainerLogs,
    pub follow_logs: FollowContainerLogs,
    pub install: InstallApp,
    pub status: GetInstallStatus,
    pub update: UpdateApp,
    pub uninstall: UninstallApp,
}

/// Routes under `/api/v1/apps`.
pub fn routes(state: AppsState) -> Router {
    Router::new()
        .route("/", get(list_apps::handle))
        .route("/install", post(install::handle))
        .route("/containers", get(list_containers::handle))
        .route("/containers/{id}/logs", get(container_logs::handle))
        .route("/containers/{id}/logs/stream", get(follow_logs::handle))
        .route("/containers/{id}/{action}", post(control_container::handle))
        .route("/{id}", delete(uninstall::handle))
        .route("/{id}/status", get(install_status::handle))
        .route("/{id}/status/stream", get(stream_status::handle))
        .route("/{id}/update", post(update::handle))
        .route("/{id}/{action}", post(control_app::handle))
        .with_state(state)
}

/// Query flags such as `deleteData=1`.
fn flag(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true"))
}

/// Unix seconds as RFC 3339 UTC; out-of-range values read as the epoch.
fn rfc3339(unix_seconds: i64) -> String {
    OffsetDateTime::from_unix_timestamp(unix_seconds)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_default()
}
