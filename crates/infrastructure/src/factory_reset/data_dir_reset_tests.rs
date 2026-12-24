#![allow(clippy::unwrap_used)]

use std::fs;

use lar_domain::factory_reset::ResetStager;

use super::*;

/// A data folder with a database, an app folder, user files inside it (the
/// development layout) and an earlier backup.
fn data_dir() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(d.join("lar.db"), "db").unwrap();
    fs::write(d.join("lar.db-wal"), "wal").unwrap();
    fs::create_dir_all(d.join("apps/web")).unwrap();
    fs::write(d.join("apps/web/docker-compose.yml"), "services: {}").unwrap();
    fs::create_dir_all(d.join("files/Photos")).unwrap();
    fs::write(d.join("files/Photos/a.jpg"), "jpg").unwrap();
    fs::create_dir_all(d.join("backups/factory-reset-old")).unwrap();
    tmp
}

#[test]
fn without_a_marker_nothing_moves() {
    let tmp = data_dir();
    assert_eq!(apply_pending(tmp.path(), &[]).unwrap(), None);
    assert!(tmp.path().join("lar.db").exists());
}

#[tokio::test]
async fn a_staged_reset_moves_the_state_and_keeps_user_files() {
    let tmp = data_dir();
    let d = tmp.path();
    let name = DataDirReset::new(d).stage(OldState::Keep).await.unwrap();
    assert!(name.as_str().starts_with("factory-reset-2"), "{name}");
    assert!(d.join("lar.db").exists(), "staging alone erases nothing");

    let files = d.join("files");
    let backup = apply_pending(d, &[&files]).unwrap().unwrap();
    assert_eq!(backup, d.join("backups").join(name.as_str()));
    assert_eq!(fs::read_to_string(backup.join("lar.db")).unwrap(), "db");
    assert_eq!(fs::read_to_string(backup.join("lar.db-wal")).unwrap(), "wal");
    assert!(backup.join("apps/web/docker-compose.yml").exists());
    assert!(!d.join("lar.db").exists() && !d.join("apps").exists());
    assert_eq!(fs::read_to_string(d.join("files/Photos/a.jpg")).unwrap(), "jpg");
    assert!(d.join("backups/factory-reset-old").exists(), "older backups stay");
    assert!(!d.join(MARKER).exists());
    assert_eq!(apply_pending(d, &[&files]).unwrap(), None, "runs once");
}

#[test]
fn a_half_done_reset_finishes_on_the_next_start() {
    let tmp = data_dir();
    let d = tmp.path();
    fs::write(d.join(MARKER), "factory-reset-x\n").unwrap();
    fs::create_dir_all(d.join("backups/factory-reset-x")).unwrap();
    fs::rename(d.join("lar.db"), d.join("backups/factory-reset-x/lar.db")).unwrap();
    apply_pending(d, &[]).unwrap().unwrap();
    let backup = d.join("backups/factory-reset-x");
    assert!(backup.join("lar.db").exists() && backup.join("lar.db-wal").exists());
    assert!(
        backup.join("files/Photos/a.jpg").exists(),
        "no keep list: moved too"
    );
}

#[tokio::test]
async fn erasing_leaves_no_factory_reset_backup() {
    let tmp = data_dir();
    let d = tmp.path();
    fs::create_dir_all(d.join("backups/mine")).unwrap();
    DataDirReset::new(d).stage(OldState::Erase).await.unwrap();
    let files = d.join("files");
    apply_pending(d, &[&files]).unwrap().unwrap();
    let left: Vec<_> = fs::read_dir(d.join("backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["mine"]);
    assert_eq!(fs::read_to_string(d.join("files/Photos/a.jpg")).unwrap(), "jpg");
    assert!(!d.join("lar.db").exists() && !d.join(MARKER).exists());
}

#[test]
fn a_tampered_marker_is_refused() {
    let tmp = data_dir();
    fs::write(tmp.path().join(MARKER), "../../etc").unwrap();
    assert!(apply_pending(tmp.path(), &[]).is_err());
    assert!(tmp.path().join("lar.db").exists());
}

#[tokio::test]
async fn factory_reset_keeps_oauth_only_in_the_database_backup() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let db = crate::db::open(&dir.join("lar.db")).await.unwrap();
    sqlx::query(
        "INSERT INTO cloudflare_oauth_grant (id, access_token, refresh_token, expires_at, obtained_at)
         VALUES (1, 'fixture-access', 'fixture-refresh', 3600000, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    db.close().await;
    DataDirReset::new(dir).stage(OldState::Keep).await.unwrap();
    let backup = apply_pending(dir, &[]).unwrap().unwrap();
    let fresh = crate::db::open(&dir.join("lar.db")).await.unwrap();
    let original = crate::db::open(&backup.join("lar.db")).await.unwrap();
    for (pool, expected) in [(&fresh, 0_i64), (&original, 1_i64)] {
        let grants: i64 = sqlx::query_scalar("SELECT count(*) FROM cloudflare_oauth_grant")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(grants, expected);
    }
}
