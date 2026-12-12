//! Background work on apps: install, update, roll back and remove run as jobs
//! that answer `202` right away; the UI follows them on `GET /events`, their
//! logs on `GET /jobs/{id}/log`, and app icons on `GET /presence`.

mod compose;
mod compose_check;
mod compose_put;
mod compose_reset;
mod convert;
mod custom;
mod data_location;
mod dto;
mod events;
mod form;
mod gpu;
mod install;
mod install_cost;
mod job_log;
mod job_log_stream;
mod list;
mod localized_dto;
mod move_data;
mod permissions_dto;
mod plan;
mod plan_env_dto;
mod presence;
mod protection;
mod remove;
mod repair_permissions;
mod rollback;
mod settings;
mod settings_advanced_dto;
mod settings_defaults_dto;
mod settings_dto;
mod settings_patch;
mod update;
mod updates;
mod versions;

use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::apps::{
    CheckAppCompose, CheckUpdates, ConvertCustomApp, EditAppCompose, FollowJobLog, GetAppCompose,
    GetAppSettings, GetAppVersions, GetGpu, GetJobLog, InstallCustomApp, InstallStoreApp, ListJobs,
    ListPresence, PlanInstall, RemoveApp, RepairAppPermissions, ResetAppCompose, RollbackApp, UpdateApp,
    UpdateAppSettings, WatchAppEvents,
};

pub use compose::{AppComposeDto, ComposeRequest};
pub use compose_check::ComposeCheckDto;
pub use convert::{ConvertRequest, ConvertedAppDto};
pub use custom::CustomAppRequest;
pub use dto::{JobDto, JobKindDto, JobPhaseDto, JobTicketDto};
pub use events::ContainerEventDto;
pub use form::{AppFormDto, EnvVarDto, FormPortDto, FormVolumeDto};
pub use gpu::GpuDto;
pub use install::InstallRequest;
pub use install_cost::InstallCostDto;
pub use job_log::{JobLogDto, JobLogLevelDto, JobLogLineDto};
pub use localized_dto::LocalizedTextDto;
pub use permissions_dto::PermissionsDto;
pub use plan::{InstallPreviewDto, PlannedPortDto};
pub use plan_env_dto::{EnvNeedDto, PlannedEnvDto};
pub use repair_permissions::RepairPermissionsDto;
pub use settings_advanced_dto::{
    EnvOverrideDto, ImageTagOverrideDto, LabelOverrideDto, PortOverrideDto, PortProtocolDto,
    VolumeOverrideDto,
};
pub use settings_defaults_dto::{ServiceBindDto, ServiceDefaultsDto, ServiceNetworkDto};
pub use settings_dto::{
    AppNetworkDto, AppSettingsDto, AppSettingsPatch, GpuModeDto, ImagePolicyDto, RestartPolicyDto,
};
pub use settings_patch::AppSettingsSaved;
pub use update::UpdateRequest;
pub use updates::AppUpdateDto;
pub use versions::{AppVersionsDto, ServiceImageDto, UpdateKindDto};

/// Use cases behind the job routes.
#[derive(Debug, Clone)]
pub struct AppJobsState {
    pub plan: PlanInstall,
    pub install: InstallStoreApp,
    pub custom: InstallCustomApp,
    pub convert: ConvertCustomApp,
    pub update: UpdateApp,
    pub rollback: RollbackApp,
    pub remove: RemoveApp,
    pub move_data: lar_application::apps::MoveAppData,
    pub repair_permissions: RepairAppPermissions,
    pub settings: GetAppSettings,
    pub update_settings: UpdateAppSettings,
    pub compose: GetAppCompose,
    pub check_compose: CheckAppCompose,
    pub edit_compose: EditAppCompose,
    pub reset_compose: ResetAppCompose,
    pub gpu: GetGpu,
    pub jobs: ListJobs,
    pub job_log: GetJobLog,
    pub follow_log: FollowJobLog,
    pub presence: ListPresence,
    pub updates: Arc<CheckUpdates>,
    pub versions: GetAppVersions,
    pub events: WatchAppEvents,
}

/// Job routes, merged under `/api/v1/apps` next to [`super::routes`].
pub fn job_routes(state: AppJobsState) -> Router {
    Router::new()
        .route("/plan", get(plan::handle))
        .route("/install", post(install::handle))
        .route("/{id}/install-cost", get(install_cost::handle))
        .route("/custom", post(custom::handle))
        .route("/custom/convert", post(convert::handle))
        .route("/jobs", get(list::handle))
        .route("/jobs/{id}/log", get(job_log::handle))
        .route("/jobs/{id}/log/stream", get(job_log_stream::handle))
        .route("/presence", get(presence::handle))
        .route("/updates", get(updates::handle))
        .route("/gpu", get(gpu::handle))
        .route("/events", get(events::handle))
        .route("/{id}", delete(remove::handle))
        .route("/{id}/update", post(update::handle))
        .route("/{id}/protection", get(protection::get).put(protection::put))
        .route("/{id}/protection/recover", post(protection::recover))
        .route("/{id}/rollback", post(rollback::handle))
        .route("/{id}/data-location", get(data_location::handle))
        .route("/{id}/move-data/{uuid}", post(move_data::handle))
        .route("/{id}/repair-permissions", post(repair_permissions::handle))
        .route("/{id}/versions", get(versions::handle))
        .route(
            "/{id}/settings",
            get(settings::handle).patch(settings_patch::handle),
        )
        .route(
            "/{id}/compose",
            get(compose::handle)
                .put(compose_put::handle)
                .delete(compose_reset::handle),
        )
        .route("/{id}/compose/check", post(compose_check::handle))
        .with_state(state)
}
