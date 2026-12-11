//! Backups: plans, runs, snapshots and restores (`docs/features/backups.md`).

mod activity;
mod copy_items;
mod create_plan;
mod delete_plan;
mod deps;
mod get_backups;
mod list_runs;
mod list_snapshots;
mod restore_snapshot;
mod start_backup;
mod update_plan;

#[cfg(test)]
mod fakes;
#[cfg(test)]
mod tests;

pub use activity::{Activity, RestoreState, RestoreStatus};
pub use create_plan::CreatePlan;
pub use delete_plan::DeletePlan;
pub use deps::BackupDeps;
pub use get_backups::{BackupsOverview, GetBackups, PlanOverview};
pub use list_runs::ListRuns;
pub use list_snapshots::ListSnapshots;
pub use restore_snapshot::{RestoreSnapshot, RestoreTarget};
pub use start_backup::StartBackup;
pub use update_plan::UpdatePlan;
