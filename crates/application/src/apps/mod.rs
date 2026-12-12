mod app_protection;
mod auto_update_apps;
mod check_app_compose;
mod check_app_framing;
mod check_updates;
mod consent;
mod control_app;
mod convert_custom_app;
mod download_app_logs;
mod edit_app_compose;
mod follow_job_log;
mod get_app_compose;
mod get_app_logs;
mod get_app_settings;
mod get_app_stats;
mod get_app_versions;
mod get_gpu;
mod get_job_log;
mod image_versions;
mod install_cost;
mod install_custom_app;
mod install_env;
mod install_store_app;
mod job_board;
mod job_handle;
mod job_notification;
mod list_apps;
mod list_apps_usage;
mod list_jobs;
mod list_presence;
mod move_app_data;
mod open_app_frame;
mod plan_install;
mod remove_app;
mod repair_app_permissions;
mod reset_app_compose;
mod rollback_app;
mod rollback_images;
mod runtime;
mod runtime_failure;
mod runtime_owner;
mod runtime_pull;
mod settings_check;
mod update_app;
mod update_app_settings;
mod watch_app_events;

#[cfg(test)]
mod advanced_settings_tests;
#[cfg(test)]
mod compose_editor_tests;
#[cfg(test)]
pub(crate) mod fakes;
#[cfg(test)]
mod fakes_settings;
#[cfg(test)]
mod fakes_world;
#[cfg(test)]
mod image_tags_tests;
#[cfg(test)]
mod job_board_tests;

pub use app_protection::{AppProtection, ProtectionView};
pub use auto_update_apps::{AutoUpdateApps, AutoUpdateRound};
pub use check_app_compose::{CheckAppCompose, ComposeCheck, ComposeProblem};
pub use check_app_framing::CheckAppFraming;
pub use check_updates::{AppUpdate, CheckUpdates};
pub use consent::ConsentCheck;
pub use control_app::ControlApp;
pub use convert_custom_app::{ConvertCustomApp, CustomDraft};
pub use download_app_logs::DownloadAppLogs;
pub use edit_app_compose::EditAppCompose;
pub use follow_job_log::FollowJobLog;
pub use get_app_compose::{AppCompose, GetAppCompose};
pub use get_app_logs::GetAppLogs;
pub use get_app_settings::{AppSettingsView, GetAppSettings};
pub use get_app_stats::{AppUsage, GetAppStats};
pub use get_app_versions::{AppVersions, GetAppVersions};
pub use get_gpu::GetGpu;
pub use get_job_log::GetJobLog;
pub use install_cost::InstallCost;
pub use install_custom_app::InstallCustomApp;
pub use install_store_app::InstallStoreApp;
pub use job_board::{JobBoard, JobHandle};
pub use list_apps::{AppView, AppsOverview, ListApps};
pub use list_apps_usage::{AppUsageEntry, ListAppsUsage};
pub use list_jobs::ListJobs;
pub use list_presence::{ListPresence, PresenceChange, PresenceEntry, PresenceOverview};
pub use move_app_data::MoveAppData;
pub use open_app_frame::OpenAppFrame;
pub use plan_install::{InstallPreview, PlanInstall};
pub use remove_app::RemoveApp;
pub use repair_app_permissions::RepairAppPermissions;
pub use reset_app_compose::ResetAppCompose;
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
