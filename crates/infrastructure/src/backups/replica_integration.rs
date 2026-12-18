//! Real encrypted transfer through the rclone backend, isolated from any account.

use super::*;
use crate::backups::PortableSnapshots;
use crate::cloud_drives::{RcloneConfigDir, SqliteCloudDriveRepository};
use std::sync::Arc;

#[tokio::test]
#[ignore = "requires restic and rclone, uses a local alias"]
async fn replica_replays_an_unacknowledged_delivery_and_recovers_with_original_password() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let engine = Arc::new(engine(&root).await);
    let source = repo("Local");
    engine.open_or_init(&source).await.unwrap();
    let input = root.join("photo.jpg");
    std::fs::write(&input, "a photo").unwrap();
    let copied = engine
        .copy(&source, &Subject::Files, std::slice::from_ref(&input), &[])
        .await
        .unwrap();

    let pool = crate::db::memory().await.unwrap();
    sqlx::query("INSERT INTO cloud_drives_entries (name, provider, client_id, client_secret, read_only) VALUES ('Private','googleDrive','test-client',lower(hex(randomblob(16))),0)")
        .execute(&pool)
        .await
        .unwrap();
    let configs = RcloneConfigDir::new(root.join("connections"));
    configs.ensure_dir().await.unwrap();
    let target = PortableSnapshots::new(
        engine.clone(),
        configs.clone(),
        SqliteCloudDriveRepository::new(pool),
    );
    let to = ReplicaStatus {
        drive: 1,
        name: "Private".into(),
        folder: ReplicaFolder::from_key("0123456789abcdef0123456789abcdef").unwrap(),
        keep_last: 3,
        sent: 0,
        missed: 0,
        pending: 1,
        last_sent: None,
        retry_at: None,
    };
    assert!(target.send(&source, &copied.snapshot, &to).await.is_err());
    std::fs::write(
        configs.config_path(1),
        format!("[lar]\ntype = alias\nremote = {}/drive\n", root.display()),
    )
    .unwrap();
    for _ in 0..2 {
        target.send(&source, &copied.snapshot, &to).await.unwrap();
    }
    let remote = BackupRepo {
        folder: rel(&format!("drive/{}", to.folder.as_str())),
        password: source.password.clone(),
    };
    let snapshots = engine.snapshots(&remote).await.unwrap();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(engine.snapshots(&source).await.unwrap().len(), 1);
    engine
        .restore_to(&remote, &snapshots[0].id, &rel("Recovered"))
        .await
        .unwrap();
    let restored = root.join("Recovered").join(input.strip_prefix("/").unwrap());
    assert_eq!(std::fs::read_to_string(restored).unwrap(), "a photo");
}
