//! Composition of the backups feature: restic over folders of Files, the
//! plan and run tables, and the apps runtime for stopping apps while copied.

use std::sync::Arc;

use lar_api::backups::BackupsState;
use lar_application::backups::{
    BackupDeps, CreatePlan, DeletePlan, GetBackups, ListRuns, ListSnapshots, RestoreSnapshot, RunScheduled,
    StartBackup, StartRestoreTest, UpdatePlan,
};
use lar_domain::auth::Clock;
use lar_domain::backups::RunStore;
use lar_domain::notifications::Notifier;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::backups::{
    LocalBackupSources, ResticEngine, SourceLayout, SqlitePlanStore, SqliteRunStore,
};
use lar_infrastructure::power::DateOffset;
use tokio_util::sync::CancellationToken;

use crate::config::Config;

/// The feature's state, with its schedule loop started (it stops with
/// `cancel`). Runs cut short by the last stop are marked interrupted first, so
/// none shows as running forever.
pub async fn build(
    config: &Config,
    db: SqlitePool,
    apps: &crate::apps_wiring::Apps,
    clock: Arc<dyn Clock>,
    notifier: Arc<dyn Notifier>,
    cancel: CancellationToken,
) -> BackupsState {
    let runs = Arc::new(SqliteRunStore::new(db.clone()));
    if let Err(e) = runs.interrupt_unfinished(clock.now()).await {
        tracing::warn!(error = %e, "backups: could not close unfinished runs");
    }
    let cache = config.data_dir.join("cache").join("restic");
    if let Err(e) = std::fs::create_dir_all(&cache) {
        tracing::warn!(error = %e, "backups: could not create the restic cache");
    }
    let layout = SourceLayout {
        data_dir: config.data_dir.clone(),
        files_root: config.files_root.clone(),
        apps_dir: config.data_dir.join("apps"),
        // restic's cache and the restore test's scratch folder live here.
        cache: config.data_dir.join("cache"),
    };
    let engine = Arc::new(ResticEngine::new(
        "restic".into(),
        config.files_root.clone(),
        cache,
        config.data_dir.join("cache").join("restore-test"),
    ));
    let exporter = lar_infrastructure::backups::PortableSnapshots::new(
        engine.clone(),
        lar_infrastructure::cloud_drives::RcloneConfigDir::new(config.data_dir.join("cloud-drives")),
        lar_infrastructure::cloud_drives::SqliteCloudDriveRepository::new(db.clone()),
    );
    let points = Arc::new(lar_infrastructure::apps::SqliteUpdatePoints(db.clone()));
    let exporter = Arc::new(exporter);
    let backup_activity = apps.backup_activity.clone();
    let apps = &apps.runtime;
    let deps = BackupDeps {
        replica: Some(lar_application::backups::ReplicaPorts {
            store: Arc::new(lar_infrastructure::backups::SqliteReplicaStore(db.clone())),
            target: exporter.clone(),
        }),
        plans: Arc::new(SqlitePlanStore::new(db.clone())),
        runs,
        engine: engine.clone(),
        sources: Arc::new(LocalBackupSources::new(layout, db)),
        apps: apps.repo.clone(),
        containers: apps.engine.clone(),
        tasks: apps.tasks.clone(),
        clock,
        activity: backup_activity,
        notifier,
        offset: Arc::new(DateOffset::system()),
    };
    apps.protection
        .get_or_init(|| lar_application::apps::AppProtection::new(deps.clone(), points))
        .resume_interrupted(apps)
        .await;
    crate::backups_schedule::spawn(
        RunScheduled::new(deps.clone()),
        crate::backups_schedule::BOOT_GRACE,
        cancel,
    );
    BackupsState {
        replica: lar_application::backups::ManageReplica(deps.clone()),
        export: lar_application::backups::ExportSnapshot::new(deps.clone(), exporter),
        get: GetBackups::new(deps.clone()),
        create: CreatePlan::new(deps.clone()),
        update: UpdatePlan::new(deps.clone()),
        delete: DeletePlan::new(deps.clone()),
        start: StartBackup::new(deps.clone()),
        runs: ListRuns::new(deps.clone()),
        snapshots: ListSnapshots::new(deps.clone()),
        trial: lar_application::backups::TestBackupApp::new(deps.clone()),
        restore: RestoreSnapshot::new(deps.clone()),
        versions: lar_application::backups::FileVersions::new(deps.clone(), engine),
        test: StartRestoreTest::new(deps),
    }
}
