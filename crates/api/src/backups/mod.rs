//! Routes under `/api/v1/backups`: plans, runs, snapshots and restores
//! (`docs/features/backups.md`).

mod app_trial;
mod create_plan;
mod delete_plan;
mod dto;
mod export_download;
mod export_drive;
mod file_versions;
mod get;
mod list_runs;
mod list_snapshots;
mod plan_settings_dto;
mod recovery_repository;
mod recovery_restore;
mod recovery_snapshots;
mod replica;
mod restore;
mod restore_file;
mod run;
mod schedule_dto;
mod test;
mod update_plan;

use axum::Router;
use axum::routing::{get, post, put};
use lar_application::backups::{
    CreatePlan, DeletePlan, GetBackups, ListRuns, ListSnapshots, RestoreSnapshot, StartBackup,
    StartRestoreTest, UpdatePlan,
};
use lar_domain::DomainError;

pub use create_plan::{CreatedPlanDto, NewPlanDto};
pub use dto::{
    BackupsDto, ItemDto, PlanDto, PlanSettingsDto, RestoreDto, RestoreStateDto, RetentionDto, RunDto,
    RunStateDto, SnapshotDto, SubjectDto, SubjectKindDto,
};
pub use file_versions::{FileVersionDto, FileVersionInputDto};
pub use recovery_repository::RecoveryRepositoryDto;
pub use restore::{RestoreInputDto, RestoreToDto};
pub use schedule_dto::{BackupScheduleDto, RestoreTestDto};

/// Use cases of the backups feature.
#[derive(Debug, Clone)]
pub struct BackupsState {
    /// Secondary Drive destination and its queue.
    pub replica: lar_application::backups::ManageReplica,
    /// Portable encrypted downloads and cloud transfers.
    pub export: lar_application::backups::ExportSnapshot,
    pub get: GetBackups,
    pub create: CreatePlan,
    pub update: UpdatePlan,
    pub delete: DeletePlan,
    pub start: StartBackup,
    pub runs: ListRuns,
    pub snapshots: ListSnapshots,
    pub trial: lar_application::backups::TestBackupApp,
    pub restore: RestoreSnapshot,
    /// Previous versions of one file from a saved backup.
    pub versions: lar_application::backups::FileVersions,
    pub test: StartRestoreTest,
}

/// Routes under `/api/v1/backups`.
pub fn routes(state: BackupsState) -> Router {
    Router::new()
        .route("/", get(get::handle))
        .route("/plans/{id}/versions", get(file_versions::handle))
        .route(
            "/plans/{id}/snapshots/{snapshot}/file",
            post(restore_file::handle),
        )
        .route("/plans", post(create_plan::handle))
        .route("/recovery/snapshots", post(recovery_snapshots::handle))
        .route(
            "/recovery/snapshots/{snapshot}/restore",
            post(recovery_restore::handle),
        )
        .route(
            "/plans/{id}",
            put(update_plan::handle).delete(delete_plan::handle),
        )
        .route("/plans/{id}/run", post(run::handle))
        .route("/plans/{id}/test", post(test::handle))
        .route(
            "/plans/{id}/replica",
            get(replica::status).put(replica::enable).delete(replica::disable),
        )
        .route("/plans/{id}/replica/retry", post(replica::retry))
        .route("/plans/{id}/runs", get(list_runs::handle))
        .route("/plans/{id}/snapshots", get(list_snapshots::handle))
        .route(
            "/plans/{id}/snapshots/{snapshot}/test-app",
            post(app_trial::handle),
        )
        .route(
            "/plans/{id}/snapshots/{snapshot}/download",
            get(export_download::handle),
        )
        .route(
            "/plans/{id}/snapshots/{snapshot}/drive/{drive}",
            post(export_drive::handle),
        )
        .route("/plans/{id}/snapshots/{snapshot}/restore", post(restore::handle))
        .with_state(state)
}

/// Runs `work` in a task of its own, so a client that goes away mid-request
/// cannot leave a repository or plan half made.
async fn detached<T: Send + 'static>(
    what: &'static str,
    work: impl Future<Output = Result<T, DomainError>> + Send + 'static,
) -> Result<T, DomainError> {
    tokio::spawn(work)
        .await
        .map_err(|e| DomainError::external(what, e))?
}
