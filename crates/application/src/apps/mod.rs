mod auto_update_apps;
mod check_updates;
mod control_app;
mod convert_custom_app;
mod get_app_logs;
mod get_app_settings;
mod get_app_stats;
mod get_app_versions;
mod get_gpu;
mod image_versions;
mod install_custom_app;
mod install_store_app;
mod job_board;
mod list_apps;
mod list_jobs;
mod plan_install;
mod remove_app;
mod rollback_app;
mod runtime;
mod update_app;
mod update_app_settings;
mod watch_app_events;

#[cfg(test)]
pub(crate) mod fakes;
#[cfg(test)]
mod fakes_settings;
#[cfg(test)]
mod fakes_world;

pub use auto_update_apps::{AutoUpdateApps, AutoUpdateRound};
pub use check_updates::{AppUpdate, CheckUpdates};
pub use control_app::ControlApp;
pub use convert_custom_app::{ConvertCustomApp, CustomDraft};
pub use get_app_logs::GetAppLogs;
pub use get_app_settings::{AppSettingsView, GetAppSettings};
pub use get_app_stats::{AppUsage, GetAppStats};
pub use get_app_versions::{AppVersions, GetAppVersions};
pub use get_gpu::GetGpu;
pub use install_custom_app::InstallCustomApp;
pub use install_store_app::InstallStoreApp;
pub use job_board::{JobBoard, JobHandle};
pub use list_apps::{AppView, AppsOverview, ListApps};
pub use list_jobs::ListJobs;
pub use plan_install::{InstallPreview, PlanInstall};
pub use remove_app::RemoveApp;
pub use rollback_app::RollbackApp;
pub use runtime::{AppsRuntime, JobTicket};
pub use update_app::UpdateApp;
pub use update_app_settings::UpdateAppSettings;
pub use watch_app_events::WatchAppEvents;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, InstalledApp};

/// The app's record, or `NotFound` naming it.
async fn require(repo: &dyn AppRepository, id: &AppId) -> Result<InstalledApp, DomainError> {
    repo.get(id)
        .await?
        .ok_or_else(|| DomainError::NotFound(format!("app {id}")))
}
