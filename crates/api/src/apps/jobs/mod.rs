//! Background work on apps: install, update, roll back and remove run as jobs
//! that answer `202` right away; the UI follows them on `GET /events`.

mod custom;
mod dto;
mod events;
mod install;
mod list;
mod plan;
mod remove;
mod rollback;
mod update;
mod updates;

use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::apps::{
    CheckUpdates, InstallCustomApp, InstallStoreApp, ListJobs, PlanInstall, RemoveApp, RollbackApp,
    UpdateApp, WatchAppEvents,
};

pub use custom::CustomAppRequest;
pub use dto::{JobDto, JobKindDto, JobPhaseDto, JobTicketDto};
pub use events::ContainerEventDto;
pub use install::InstallRequest;
pub use plan::{InstallPreviewDto, PermissionsDto, PlannedPortDto};
pub use updates::AppUpdateDto;

/// Use cases behind the job routes.
#[derive(Debug, Clone)]
pub struct AppJobsState {
    pub plan: PlanInstall,
    pub install: InstallStoreApp,
    pub custom: InstallCustomApp,
    pub update: UpdateApp,
    pub rollback: RollbackApp,
    pub remove: RemoveApp,
    pub jobs: ListJobs,
    pub updates: Arc<CheckUpdates>,
    pub events: WatchAppEvents,
}

/// Job routes, merged under `/api/v1/apps` next to [`super::routes`].
pub fn job_routes(state: AppJobsState) -> Router {
    Router::new()
        .route("/plan", get(plan::handle))
        .route("/install", post(install::handle))
        .route("/custom", post(custom::handle))
        .route("/jobs", get(list::handle))
        .route("/updates", get(updates::handle))
        .route("/events", get(events::handle))
        .route("/{id}", delete(remove::handle))
        .route("/{id}/update", post(update::handle))
        .route("/{id}/rollback", post(rollback::handle))
        .with_state(state)
}
