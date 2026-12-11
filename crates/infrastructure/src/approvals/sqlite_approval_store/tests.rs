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
    let pool = crate::db::memory().await.unwrap();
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
