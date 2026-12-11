#![allow(clippy::unwrap_used)]

use super::*;
use crate::db;

async fn server(dir: &Path, name: &str) -> SqliteSettingsSnapshot {
    let pool = db::open(&dir.join(format!("{name}.db"))).await.unwrap();
    SqliteSettingsSnapshot::new(pool, dir.join(format!("{name}-scratch")))
}

async fn count(pool: &SqlitePool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[tokio::test]
async fn settings_move_and_sessions_stay_behind() {
    let dir = tempfile::tempdir().unwrap();
    let old = server(dir.path(), "old").await;
    sqlx::query("INSERT INTO auth_users (id, username, password_hash) VALUES (1, 'lucas', 'h')")
        .execute(&old.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO settings_values (key, value) VALUES ('server.name', '\"Casa\"')")
        .execute(&old.pool)
        .await
        .unwrap();
    let file = old.export().await.unwrap();
    assert!(!file.windows(14).any(|w| w == b"system_history"));

    let new = server(dir.path(), "new").await;
    sqlx::query("INSERT INTO auth_users (id, username, password_hash) VALUES (7, 'other', 'h')")
        .execute(&new.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO auth_sessions (token_hash, user_id, created_at, expires_at) VALUES (x'01', 7, 0, 9)",
    )
    .execute(&new.pool)
    .await
    .unwrap();
    let report = new.import(file).await.unwrap();
    assert_eq!(count(&new.pool, "SELECT COUNT(*) FROM auth_sessions").await, 0);
    assert!(report.tables >= 2);
    assert_eq!(
        count(
            &new.pool,
            "SELECT COUNT(*) FROM auth_users WHERE username = 'lucas'"
        )
        .await,
        1
    );
    assert_eq!(count(&new.pool, "SELECT COUNT(*) FROM auth_users").await, 1);
    assert_eq!(
        count(
            &new.pool,
            "SELECT COUNT(*) FROM settings_values WHERE key = 'server.name'"
        )
        .await,
        1
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join("new-scratch")).unwrap().count(),
        0
    );
}

#[tokio::test]
async fn refuses_other_files() {
    let dir = tempfile::tempdir().unwrap();
    let s = server(dir.path(), "x").await;
    assert_eq!(
        s.import(b"hello".to_vec()).await.unwrap_err().code(),
        Some("settings_transfer_not_a_file")
    );
    let mut empty = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(dir.path().join("e.db"))
            .create_if_missing(true),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TABLE t (a)")
        .execute(&mut empty)
        .await
        .unwrap();
    empty.close().await.unwrap();
    let bytes = std::fs::read(dir.path().join("e.db")).unwrap();
    assert_eq!(
        s.import(bytes).await.unwrap_err().code(),
        Some("settings_transfer_not_a_file")
    );
}
