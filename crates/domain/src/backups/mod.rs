//! Backups: encrypted copies of the LarOS settings, of each app and of chosen
//! folders in a restic repository the user picks, thinned by a retention
//! policy and restorable item by item (`docs/features/backups.md`).

mod app_mounts;
mod engine;
mod password;
mod plan;
mod plan_store;
mod restore;
mod retention;
mod run;
mod run_store;
mod snapshot;
mod sources;
mod subject;

pub use app_mounts::{AppMount, MountSelection, select_mounts};
pub use engine::{BackupEngine, BackupRepo, CopyStats, RepoOpening};
pub use password::BackupPassword;
pub use plan::{AppSelection, BackupPlan, NewPlan, PlanId, PlanSettings};
pub use plan_store::PlanStore;
pub use restore::{restorable_paths, restore_folder_name};
pub use retention::Retention;
pub use run::{BackupRun, ItemOutcome, ItemResult, RunId, RunState};
pub use run_store::RunStore;
pub use snapshot::{Snapshot, SnapshotId};
pub use sources::{BackupSources, SourcePaths};
pub use subject::Subject;
