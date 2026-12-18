//! Backups adapters: restic, the plan and run tables, and the sources of
//! each item (`docs/features/backups.md`).

mod app_trial;
mod export;
mod local_backup_sources;
mod plan_row;
mod replica_target;
mod restic_command;
mod restic_engine;
mod restic_file_versions;
mod restic_json;
mod restic_recovery;
mod restic_restore_folder;
mod restic_verify;
mod sqlite_plan_store;
mod sqlite_replica_store;
mod sqlite_run_store;
mod swap;

pub use export::PortableSnapshots;
pub use local_backup_sources::{LocalBackupSources, STAGING, SourceLayout};
pub use restic_engine::ResticEngine;
pub use sqlite_plan_store::SqlitePlanStore;
pub use sqlite_replica_store::SqliteReplicaStore;
pub use sqlite_run_store::SqliteRunStore;

fn db(e: sqlx::Error) -> lar_domain::DomainError {
    lar_domain::DomainError::external("database", e)
}
