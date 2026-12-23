#![allow(clippy::unwrap_used)]

use lar_domain::api_tokens::{ApiTokenName, ApiTokenScope, ApiTokenSecret, ApiTokenStore, NewApiToken};
use lar_domain::auth::{UserRepository, Username};

use super::*;
use crate::api_tokens::SqliteApiTokenStore;
use crate::auth::SqliteUserRepository;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

async fn world() -> (SqliteApprovalStore, i64, i64) {
    world_with(crate::db::memory().await.unwrap()).await
}

async fn world_with(pool: SqlitePool) -> (SqliteApprovalStore, i64, i64) {
    let user = SqliteUserRepository::new(pool.clone())
        .create_first(&Username::parse("lucas").unwrap(), "h")
        .await
        .unwrap();
    let token = SqliteApiTokenStore::new(pool.clone())
        .create(
            NewApiToken {
                user_id: user.id,
                name: ApiTokenName::parse("Claude").unwrap(),
                scope: ApiTokenScope::Act,
                options: Default::default(),
                secret: ApiTokenSecret::from_bytes([1; 32]),
                created_at: now(),
                expires_at: None,
            },
            5,
        )
        .await
        .unwrap();
    (SqliteApprovalStore::new(pool), user.id, token.id)
}

#[tokio::test]
async fn holds_once_then_lets_the_same_request_through_once() {
    let (store, user, token) = world().await;
    let action = HeldAction::new("DELETE", "/api/v1/apps/jellyfin?deleteData=false", b"");
    let (held, new) = store.hold(user, token, &action, now()).await.unwrap();
    assert!(new);
    assert_eq!(held.token_name, "Claude");
    let (again, new) = store.hold(user, token, &action, now()).await.unwrap();
    assert_eq!((again.id, new), (held.id, false));
    assert_eq!(
        store.use_approval(held.id, token, &action, now()).await.unwrap(),
        UseOutcome::Pending
    );
    assert!(store.decide(user + 1, held.id, true, now()).await.is_err());
    store.decide(user, held.id, true, now()).await.unwrap();
    let other = HeldAction::new("DELETE", "/api/v1/apps/immich", b"");
    assert_eq!(
        store.use_approval(held.id, token, &other, now()).await.unwrap(),
        UseOutcome::Invalid
    );
    assert_eq!(
        store.use_approval(held.id, token, &action, now()).await.unwrap(),
        UseOutcome::Go
    );
    assert_eq!(
        store.use_approval(held.id, token, &action, now()).await.unwrap(),
        UseOutcome::Invalid
    );
    let listed = store.list(user, 10).await.unwrap();
    assert_eq!(listed[0].status, ApprovalStatus::Used);
}

#[tokio::test]
async fn denied_and_late_requests_never_go() {
    let (store, user, token) = world().await;
    let action = HeldAction::new("POST", "/api/v1/power/restart", b"{}");
    let (held, _) = store.hold(user, token, &action, now()).await.unwrap();
    store.decide(user, held.id, false, now()).await.unwrap();
    assert_eq!(
        store.use_approval(held.id, token, &action, now()).await.unwrap(),
        UseOutcome::Denied
    );
    let late = now() + APPROVAL_WINDOW;
    let (fresh, new) = store.hold(user, token, &action, now()).await.unwrap();
    assert!(new, "a denied request does not block asking again");
    assert!(store.decide(user, fresh.id, true, late).await.is_err());
    assert_eq!(
        store.use_approval(fresh.id, token, &action, late).await.unwrap(),
        UseOutcome::Invalid
    );
}

#[tokio::test]
async fn migration_scrubs_legacy_approvals_and_notifications_and_preserves_replay() {
    use sqlx::sqlite::SqlitePoolOptions;

    const PREVIEW_MIGRATION: i64 = 20261223170000;
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    let migrations = sqlx::migrate!("./migrations");
    migrations.run_to(PREVIEW_MIGRATION - 1, &pool).await.unwrap();
    let (store, user, token) = world_with(pool.clone()).await;
    let path = "/api/v1/network/wifi/connect?token=old-query-fixture";
    let body = br#"{"ssid":"Office","password":"old-body-fixture"}"#;
    let original = HeldAction::new("POST", path, body);
    let digest = original.digest();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO approvals_requests (user_id, token_id, token_name, method, path, body, digest, created_at)
         VALUES (?, ?, 'Office automation', 'POST', ?, CAST(? AS TEXT), ?, ?) RETURNING id",
    )
    .bind(user)
    .bind(token)
    .bind(path)
    .bind(body.as_slice())
    .bind(digest.as_slice())
    .bind(unix(now()))
    .fetch_one(&pool)
    .await
    .unwrap();
    let params = serde_json::json!([["token", "Office automation"], ["method", "POST"], ["path", path]]);
    let params = params.to_string();
    let malformed = "[[";
    let short = r#"[["token","Office automation"],["method","POST"]]"#;
    let non_text = r#"[["token","Office automation"],["method","POST"],["path",42]]"#;
    for fixture in [params.as_str(), malformed, short, non_text] {
        sqlx::query(
            "INSERT INTO notifications_entries (category, level, code, params, message, created_at)
             VALUES ('security', 'warning', 'agent_approval_requested', ?, ?, ?)",
        )
        .bind(fixture)
        .bind(format!("Office automation asks to POST {path}"))
        .bind(unix(now()))
        .execute(&pool)
        .await
        .unwrap();
    }

    sqlx::query("PRAGMA secure_delete = OFF")
        .execute(&pool)
        .await
        .unwrap();
    migrations.run_to(PREVIEW_MIGRATION, &pool).await.unwrap();
    let secure_delete: i64 = sqlx::query_scalar("PRAGMA secure_delete")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(secure_delete, 1);
    let listed = store.list(user, 10).await.unwrap();
    assert_eq!(listed[0].action.path, "/api/v1/network/wifi/connect");
    assert_eq!(listed[0].action.body, None);
    assert_eq!(listed[0].action.digest(), digest);
    let notifications: Vec<(String, String)> =
        sqlx::query_as("SELECT params, message FROM notifications_entries ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(notifications.len(), 4);
    assert!(!notifications[0].0.contains("old-query-fixture"));
    for ((actual, _), expected) in notifications[1..].iter().zip([malformed, short, non_text]) {
        assert_eq!(actual, expected);
    }
    for (_, message) in notifications {
        assert_eq!(
            message,
            "Office automation asks to POST /api/v1/network/wifi/connect"
        );
    }

    let (repeated, new) = store.hold(user, token, &original, now()).await.unwrap();
    assert_eq!((repeated.id, new), (id, false));
    store.decide(user, id, true, now()).await.unwrap();
    assert_eq!(
        store.use_approval(id, token, &original, now()).await.unwrap(),
        UseOutcome::Go
    );
}
