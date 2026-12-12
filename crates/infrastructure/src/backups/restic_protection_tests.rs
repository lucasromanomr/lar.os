//! The same storage operation as a reviewed in-place app recovery, after a schema change.

use std::os::unix::fs::MetadataExt;

use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

use super::*;

async fn database(path: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new().filename(path).create_if_missing(true);
    SqliteConnection::connect_with(&options).await.unwrap()
}

#[tokio::test]
#[ignore = "requires restic"]
async fn restores_the_old_schema_and_ownership_and_keeps_the_migrated_database_alongside() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let engine = engine(root).await;
    let repo = repo("Backups", "a long secret phrase");
    engine.open_or_init(&repo).await.unwrap();
    let app = Subject::App(AppId::parse("web").unwrap());
    let folder = root.join("AppData/web");
    let config = root.join("apps/web");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    let file = folder.join("data.db");
    let mut db = database(&file).await;
    sqlx::query("CREATE TABLE notes (title TEXT)")
        .execute(&mut db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO notes VALUES ('original')")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
    let original = std::fs::metadata(&file).unwrap();
    let first = engine
        .copy(&repo, &app, &[config, folder.clone()], &[])
        .await
        .unwrap();

    let mut db = database(&file).await;
    sqlx::query("ALTER TABLE notes RENAME COLUMN title TO description")
        .execute(&mut db)
        .await
        .unwrap();
    sqlx::query("UPDATE notes SET description='migrated'")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();

    engine
        .restore_in_place(&repo, &first.snapshot, &[folder], "approved")
        .await
        .unwrap();
    let restored = std::fs::metadata(&file).unwrap();
    assert_eq!(restored.mode(), original.mode());
    assert_eq!((restored.uid(), restored.gid()), (original.uid(), original.gid()));
    let mut old = database(&file).await;
    let title: String = sqlx::query_scalar("SELECT title FROM notes")
        .fetch_one(&mut old)
        .await
        .unwrap();
    assert_eq!(title, "original");
    let mut newer = database(&root.join("AppData/web.before-restore-approved/data.db")).await;
    let changed: String = sqlx::query_scalar("SELECT description FROM notes")
        .fetch_one(&mut newer)
        .await
        .unwrap();
    assert_eq!(changed, "migrated");
}

#[tokio::test]
async fn protection_rejects_a_partial_app_copy_even_when_restic_returns_a_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fake = root.join("restic");
    std::fs::write(
        &fake,
        r#"#!/bin/sh
echo '{"message_type":"summary","data_added":24,"snapshot_id":"123456789abcdef0"}'
exit 3
"#,
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::create_dir(root.join("Backups")).unwrap();
    let engine = ResticEngine::new(fake, root.to_owned(), root.join("cache"), root.join("scratch"));
    let dest = repo("Backups", "a long secret phrase");
    let app = Subject::App(AppId::parse("web").unwrap());
    let paths = [root.join("web")];
    assert!(engine.copy(&dest, &app, &paths, &[]).await.is_err());
    assert!(engine.copy(&dest, &Subject::Files, &paths, &[]).await.is_ok());
}
