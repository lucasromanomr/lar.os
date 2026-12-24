//! Backups: plans, runs, snapshots and restores (`docs/features/backups.md`).

mod activity;
mod app_trial;
mod copy_items;
mod create_plan;
mod delete_plan;
mod deps;
mod export_snapshot;
mod file_versions;
mod get_backups;
mod list_runs;
mod list_snapshots;
mod notices;
mod recover_interrupted;
mod replica;
mod replica_delivery;
mod restore_snapshot;
mod run_scheduled;
mod start_backup;
mod start_restore_test;
mod test_plan;
mod update_plan;

#[cfg(test)]
pub(crate) mod fakes;
#[cfg(test)]
mod schedule_tests;
#[cfg(test)]
mod tests;

pub use activity::{Activity, BusyGuard, RestoreState, RestoreStatus};
pub use app_trial::TestBackupApp;
pub use create_plan::CreatePlan;
pub use delete_plan::DeletePlan;
pub use deps::BackupDeps;
pub use export_snapshot::ExportSnapshot;
pub use file_versions::FileVersions;
pub use get_backups::{BackupsOverview, GetBackups, PlanOverview};
pub use list_runs::ListRuns;
pub use list_snapshots::ListSnapshots;
pub use recover_interrupted::RecoverInterrupted;
pub use replica::{ManageReplica, ReplicaPorts};
pub use restore_snapshot::{RestoreSnapshot, RestoreTarget};
pub use run_scheduled::{RunScheduled, Started};
pub use start_backup::StartBackup;
pub use start_restore_test::StartRestoreTest;
pub use update_plan::UpdatePlan;
