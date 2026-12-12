//! A completed local run and its queue survive reconnection to the database.

use super::*;
use crate::backups::{SqlitePlanStore, SqliteRunStore};
use lar_domain::backups::*;
use lar_domain::files::RelativePath;
use std::time::Duration;

fn copy(hex: &str) -> ItemResult {
    ItemResult {
        subject: Subject::System,
        outcome: ItemOutcome::Done {
            snapshot: SnapshotId::parse(hex).unwrap(),
            added_bytes: 8,
        },
        skipped: Vec::new(),
    }
}

#[tokio::test]
async fn replica_only_queues_successes_and_retries_unacknowledged_items() {
    let pool = crate::db::memory().await.unwrap();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1234);
    let plan = SqlitePlanStore::new(pool.clone())
        .insert(
            &NewPlan {
                settings: PlanSettings {
                    profile: BackupProfile::System,
                    name: "Local".into(),
                    system: true,
                    apps: AppSelection::All,
                    folders: vec![],
                    retention: Retention::default(),
                    stop_apps: true,
                    schedule: BackupSchedule::default(),
                    restore_test: false,
                },
                folder: RelativePath::parse("Backups").unwrap(),
                password: BackupPassword::parse("a long secret phrase").unwrap(),
            },
            now,
        )
        .await
        .unwrap()
        .id;
    sqlx::query("INSERT INTO cloud_drives_entries(name,provider) VALUES('Photos','googleDrive'),('Family','googleDrive')")
        .execute(&pool).await.unwrap();
    let runs = SqliteRunStore::new(pool.clone());
    let queue = SqliteReplicaStore(pool.clone());
    queue.enable(plan, 1, 3).await.unwrap();
    let mut failed = runs.start(plan, now).await.unwrap();
    failed.items.push(copy("01234567"));
    failed.state = RunState::Failed;
    runs.save(&failed).await.unwrap();
    assert_eq!(queue.due(now).await.unwrap(), None);
    let mut run = runs.start(plan, now).await.unwrap();
    run.items = vec![copy("aaaaaaaa"), copy("bbbbbbbb"), copy("cccccccc")];
    runs.save(&run).await.unwrap();
    assert_eq!(queue.next(plan).await.unwrap(), None);
    run.finish(now);
    runs.save(&run).await.unwrap();
    assert_eq!(queue.due(now).await.unwrap(), Some(plan));
    let first = queue.next(plan).await.unwrap().unwrap();
    assert_eq!(first.as_str(), "aaaaaaaa");
    queue.complete(plan, &first, Some(now)).await.unwrap();
    queue.complete(plan, &first, Some(now)).await.unwrap();
    runs.save(&run).await.unwrap();
    let later = now + Duration::from_secs(1800);
    queue.defer(plan, later).await.unwrap();
    let queue = SqliteReplicaStore(pool.clone());
    assert_eq!(queue.due(now).await.unwrap(), None);
    assert_eq!(queue.due(later).await.unwrap(), Some(plan));
    assert!(queue.enable(plan, 2, 3).await.is_err());
    let status = queue.status(plan).await.unwrap().unwrap();
    assert_eq!(
        (status.sent, status.pending, status.retry_at),
        (1, 2, Some(later))
    );
    let next = queue.next(plan).await.unwrap().unwrap();
    assert_eq!(next.as_str(), "bbbbbbbb");
    queue.complete(plan, &next, None).await.unwrap();
    let status = queue.status(plan).await.unwrap().unwrap();
    assert_eq!(
        (status.missed, status.pending, status.last_sent),
        (1, 1, Some(now))
    );
    queue.disable(plan).await.unwrap();
    assert_eq!(queue.next(plan).await.unwrap(), None);
    queue.enable(plan, 2, 1).await.unwrap();
    assert_ne!(queue.status(plan).await.unwrap().unwrap().folder, status.folder);
    sqlx::query("DELETE FROM cloud_drives_entries WHERE id=2")
        .execute(&pool)
        .await
        .unwrap();
    assert!(queue.status(plan).await.unwrap().is_none());
}
