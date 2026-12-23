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
async fn recovers_settings_from_a_consistent_copy_only_on_a_fresh_server() {
    let dir = tempfile::tempdir().unwrap();
    let source = server(dir.path(), "source").await;
    sqlx::query("INSERT INTO auth_users (id, username, password_hash) VALUES (1, 'previous', 'hash')")
        .execute(&source.pool)
        .await
        .unwrap();
    let app = "INSERT INTO apps_installed (id, name, source_kind, installed_at) VALUES ('demo', 'Demo', 'custom', 0)";
    sqlx::query(app).execute(&source.pool).await.unwrap();
    sqlx::query(
        "INSERT INTO backups_plans (name, folder, password, system, apps_all, apps, folders, keep_last, keep_daily, keep_weekly, keep_monthly, stop_apps, created_at, schedule_enabled)
         VALUES ('Daily', 'Disk/Backup', 'a secret phrase', 1, 1, '[]', '[]', 3, 7, 4, 6, 1, 0, 1)",
    )
    .execute(&source.pool)
    .await
    .unwrap();
    let copy = dir.path().join("copy with ? and #.db");
    sqlx::query("VACUUM INTO ?")
        .bind(copy.to_str().unwrap())
        .execute(&source.pool)
        .await
        .unwrap();
    let before = std::fs::read(&copy).unwrap();

    let fresh = server(dir.path(), "fresh").await;
    let report = fresh.recover(&copy).await.unwrap();
    assert!(report.tables >= 2);
    assert_eq!(
        count(
            &fresh.pool,
            "SELECT COUNT(*) FROM auth_users WHERE username = 'previous'"
        )
        .await,
        1
    );
    assert_eq!(count(&fresh.pool, "SELECT COUNT(*) FROM apps_installed").await, 0);
    assert_eq!(
        count(
            &fresh.pool,
            "SELECT COUNT(*) FROM backups_plans WHERE schedule_enabled = 0"
        )
        .await,
        1
    );
    assert_eq!(std::fs::read(&copy).unwrap(), before);

    let in_use = server(dir.path(), "in-use").await;
    sqlx::query(app).execute(&in_use.pool).await.unwrap();
    assert_eq!(
        in_use.recover(&copy).await.unwrap_err().code(),
        Some("backup_recovery_server_in_use")
    );
    assert_eq!(count(&in_use.pool, "SELECT COUNT(*) FROM auth_users").await, 0);
    assert_eq!(
        count(&in_use.pool, "SELECT COUNT(*) FROM apps_installed").await,
        1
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

#[tokio::test]
async fn settings_export_excludes_the_oauth_grant_and_discards_its_payload() {
    let dir = tempfile::tempdir().unwrap();
    let source = server(dir.path(), "source").await;
    let access = "fixture.oauth.export.access";
    let refresh = "fixture.oauth.export.refresh";
    sqlx::query(
        "INSERT INTO cloudflare_oauth_grant (id, access_token, refresh_token, expires_at, obtained_at)
         VALUES (1, ?, ?, 3600000, 0)",
    )
    .bind(access)
    .bind(refresh)
    .execute(&source.pool)
    .await
    .unwrap();
    let file = source.export().await.unwrap();
    for marker in ["cloudflare_oauth_grant", access, refresh] {
        assert!(
            !file
                .windows(marker.len())
                .any(|window| window == marker.as_bytes())
        );
    }
    assert_eq!(
        count(&source.pool, "SELECT COUNT(*) FROM cloudflare_oauth_grant").await,
        1
    );
}
