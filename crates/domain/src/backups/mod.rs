//! Backups: encrypted copies of the LarOS settings, of each app and of chosen
//! folders in a restic repository the user picks, thinned by a retention
//! policy and restorable item by item (`docs/features/backups.md`).

mod app_mounts;
mod app_trial;
mod engine;
mod export;
mod file_versions;
mod password;
mod plan;
mod plan_store;
mod replica;
mod restore;
mod restore_test;
mod retention;
mod run;
mod run_store;
mod schedule;
mod snapshot;
mod sources;
mod subject;

pub use app_mounts::{AppMount, MountSelection, select_mounts};
pub use app_trial::{MemosCopy, TrialFailure};
pub use engine::{BackupEngine, BackupRepo, CopyStats, RepoOpening};
pub use export::{ExportFile, SnapshotExporter};
pub use file_versions::{FileArchive, FileVersion};
pub use password::BackupPassword;
pub use plan::{AppSelection, BackupPlan, BackupProfile, NewPlan, PlanId, PlanSettings};
pub use plan_store::PlanStore;
pub use replica::{ReplicaFolder, ReplicaStatus, ReplicaStore, ReplicaTarget, validate_replica_retention};
pub use restore::{restorable_paths, restore_folder_name};
pub use restore_test::{
    MAX_TEST_RESTORE_BYTES, RestoreTest, TEST_EVERY, TestOutcome, pick_test_snapshot, test_due,
};
pub use retention::Retention;
pub use run::{BackupRun, ItemOutcome, ItemResult, RunId, RunState};
pub use run_store::RunStore;
pub use schedule::{BackupRepeat, BackupSchedule, stale_items};
pub use snapshot::{Snapshot, SnapshotId};
pub use sources::{BackupSources, SourcePaths};
pub use subject::Subject;
