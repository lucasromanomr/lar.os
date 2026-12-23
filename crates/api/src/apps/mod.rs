mod app;
mod control;
mod dependencies;
mod frame;
mod framing;
mod jobs;
mod list;
mod logs;
mod logs_download;
mod presence_dto;
mod set_dependencies;
mod stats;
mod usage;

use axum::Router;
use axum::routing::{get, post};
use lar_application::app_access::GetAppAccess;
use lar_application::apps::{
    CheckAppFraming, ControlApp, DownloadAppLogs, GetAppLogs, GetAppStats, ListApps, ListAppsUsage,
    OpenAppFrame,
};
use lar_application::cloudflare::ListAppPublicHosts;

pub use app::{
    AppDto, AppPublicAddressDto, AppSourceDto, AppStatusDto, ContainerDto, ContainerStateDto, PortDto,
};
pub use dependencies::{AppDependenciesDto, AppDependencyDto};
pub use frame::{FrameDto, FrameRequest};
pub use framing::{AppFramingDto, FramingDto};
pub use jobs::{
    AppComposeDto, ComposeCheckDto, ComposeRequest, EnvOverrideDto, ImageTagOverrideDto, LabelOverrideDto,
    PortOverrideDto, PortProtocolDto, VolumeOverrideDto,
}; // the compose editor and the user's additions to an app
pub use jobs::{
    AppFormDto, AppJobsState, AppNetworkDto, AppSettingsDto, AppSettingsPatch, AppSettingsSaved,
    AppUpdateDto, AppVersionsDto, ContainerEventDto, ConvertRequest, ConvertedAppDto, CustomAppRequest,
    EnvVarDto, FormPortDto, FormVolumeDto, GpuDto, GpuModeDto, ImagePolicyDto, InstallCostDto,
    InstallPreviewDto, InstallRequest, JobDto, JobKindDto, JobLogDto, JobLogLevelDto, JobLogLineDto,
    JobPhaseDto, JobTicketDto, PermissionsDto, PlannedPortDto, RepairPermissionsDto, RestartPolicyDto,
    ServiceImageDto, UpdateKindDto, UpdateRequest, job_routes,
};
pub use jobs::{EnvNeedDto, LocalizedTextDto, PlannedEnvDto}; // install notes and variables
pub use jobs::{ServiceBindDto, ServiceDefaultsDto, ServiceNetworkDto};
pub use list::AppsOverviewDto;
pub use logs::{LogLineDto, LogSourceDto};
pub use presence_dto::{AppPresenceDto, PresenceDto, PresenceEventDto, PresenceOverviewDto};
pub use stats::{AppUsageDto, ContainerUsageDto, NetworkTotalsDto};
pub use usage::AppUsageEntryDto;

/// Use cases of the apps feature.
#[derive(Debug, Clone)]
pub struct AppsState {
    pub list: ListApps,
    /// Request-time public names, when tunnel publications are available.
    pub public_hosts: Option<ListAppPublicHosts>,
    pub control: ControlApp,
    pub logs: GetAppLogs,
    pub download_logs: DownloadAppLogs,
    pub stats: GetAppStats,
    pub usage: ListAppsUsage,
    pub framing: CheckAppFraming,
    pub frame: OpenAppFrame,
    /// Which apps a member may see; administrators see them all.
    pub access: GetAppAccess,
}

/// Routes under `/api/v1/apps`.
pub fn routes(state: AppsState) -> Router {
    Router::new()
        .route("/", get(list::handle))
        .route("/usage", get(usage::handle))
        .route("/{id}/logs", get(logs::handle))
        .route("/{id}/logs/download", get(logs_download::handle))
        .route("/{id}/stats", get(stats::handle))
        .route("/{id}/framing", get(framing::handle))
        .route(
            "/{id}/dependencies",
            get(dependencies::handle).put(set_dependencies::handle),
        )
        .route("/{id}/frame", post(frame::handle))
        .route("/{id}/{action}", post(control::handle))
        .with_state(state)
}
