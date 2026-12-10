//! Background work on apps: install, update, roll back and remove run as jobs
//! that answer `202` right away; the UI follows them on `GET /events`.

mod convert;
mod custom;
mod dto;
mod events;
mod form;
mod gpu;
mod install;
mod list;
mod plan;
mod remove;
mod rollback;
mod settings;
mod settings_dto;
mod settings_patch;
mod update;
mod updates;
mod versions;

use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::apps::{
    CheckUpdates, ConvertCustomApp, GetAppSettings, GetAppVersions, GetGpu, InstallCustomApp,
    InstallStoreApp, ListJobs, PlanInstall, RemoveApp, RollbackApp, UpdateApp, UpdateAppSettings,
    WatchAppEvents,
};

pub use convert::{ConvertRequest, ConvertedAppDto};
pub use custom::CustomAppRequest;
pub use dto::{JobDto, JobKindDto, JobPhaseDto, JobTicketDto};
pub use events::ContainerEventDto;
pub use form::{AppFormDto, EnvVarDto, FormPortDto, FormVolumeDto};
pub use gpu::GpuDto;
pub use install::InstallRequest;
pub use plan::{InstallPreviewDto, PermissionsDto, PlannedPortDto};
pub use settings_dto::{
    AppNetworkDto, AppSettingsDto, AppSettingsPatch, GpuModeDto, ImagePolicyDto, RestartPolicyDto,
};
pub use settings_patch::AppSettingsSaved;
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
    pub settings: GetAppSettings,
    pub update_settings: UpdateAppSettings,
    pub gpu: GetGpu,
    pub jobs: ListJobs,
    pub updates: Arc<CheckUpdates>,
    pub versions: GetAppVersions,
    pub events: WatchAppEvents,
}

/// Job routes, merged under `/api/v1/apps` next to [`super::routes`].
pub fn job_routes(state: AppJobsState) -> Router {
    Router::new()
        .route("/plan", get(plan::handle))
        .route("/install", post(install::handle))
        .route("/custom", post(custom::handle))
        .route("/custom/convert", post(convert::handle))
        .route("/jobs", get(list::handle))
        .route("/updates", get(updates::handle))
        .route("/gpu", get(gpu::handle))
        .route("/events", get(events::handle))
        .route("/{id}", delete(remove::handle))
        .route("/{id}/update", post(update::handle))
        .route("/{id}/rollback", post(rollback::handle))
        .route("/{id}/versions", get(versions::handle))
        .route(
            "/{id}/settings",
            get(settings::handle).patch(settings_patch::handle),
        )
        .with_state(state)
}
