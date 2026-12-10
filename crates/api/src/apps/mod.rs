mod app;
mod control;
mod jobs;
mod list;
mod logs;
mod stats;

use axum::Router;
use axum::routing::{get, post};
use lar_application::apps::{ControlApp, GetAppLogs, GetAppStats, ListApps};

pub use app::{AppDto, AppSourceDto, AppStatusDto, ContainerDto, ContainerStateDto, PortDto};
pub use jobs::{
    AppFormDto, AppJobsState, AppNetworkDto, AppSettingsDto, AppSettingsPatch, AppSettingsSaved,
    AppUpdateDto, AppVersionsDto, ContainerEventDto, ConvertRequest, ConvertedAppDto, CustomAppRequest,
    EnvVarDto, FormPortDto, FormVolumeDto, GpuDto, GpuModeDto, ImagePolicyDto, InstallPreviewDto,
    InstallRequest, JobDto, JobKindDto, JobPhaseDto, JobTicketDto, PermissionsDto, PlannedPortDto,
    RestartPolicyDto, ServiceImageDto, UpdateKindDto, job_routes,
};
pub use list::AppsOverviewDto;
pub use logs::{LogLineDto, LogSourceDto};
pub use stats::{AppUsageDto, ContainerUsageDto};

/// Use cases of the apps feature.
#[derive(Debug, Clone)]
pub struct AppsState {
    pub list: ListApps,
    pub control: ControlApp,
    pub logs: GetAppLogs,
    pub stats: GetAppStats,
}

/// Routes under `/api/v1/apps`.
pub fn routes(state: AppsState) -> Router {
    Router::new()
        .route("/", get(list::handle))
        .route("/{id}/logs", get(logs::handle))
        .route("/{id}/stats", get(stats::handle))
        .route("/{id}/{action}", post(control::handle))
        .with_state(state)
}
