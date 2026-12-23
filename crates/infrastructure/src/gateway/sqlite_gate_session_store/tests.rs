//! Revocation through the same account and auth adapters used by the server.

use super::*;

use lar_domain::account::SessionDirectory;
use lar_domain::auth::{SessionStore, SessionToken};
use lar_domain::users::UserAdmin;
use std::time::Duration;

use crate::account::SqliteSessionDirectory;
use crate::auth::SqliteSessionStore;
use crate::users::SqliteUserAdmin;

struct World {
    pool: SqlitePool,
    gates: SqliteGateSessionStore,
    browser: SqliteSessionStore,
    users: SqliteUserAdmin,
    user: User,
    host: Hostname,
    now: SystemTime,
}

impl World {
    async fn new() -> Self {
        let pool = crate::db::memory().await.unwrap();
        let users = SqliteUserAdmin::new(pool.clone());
        let user = users
            .create(&Username::parse("member").unwrap(), "fixture", Role::Member)
            .await
            .unwrap();
        Self {
            gates: SqliteGateSessionStore::new(pool.clone()),
            browser: SqliteSessionStore::new(pool.clone()),
            pool,
            user,
            users,
            host: Hostname::parse("notes.example.com").unwrap(),
            now: SystemTime::UNIX_EPOCH + Duration::from_secs(10),
        }
    }

    async fn create_parent(&self, id: u8) -> SessionToken {
        let token = SessionToken::from_bytes([id; 32]);
        self.browser
            .create(&token, self.user.id, self.now, self.now + Duration::from_secs(40))
            .await
            .unwrap();
        token
    }

    async fn gate(&self, id: u8, parent: &SessionToken) -> SessionDigest {
        let token = SessionDigest::of(&SessionToken::from_bytes([id; 32]));
        assert!(
            self.gates
                .create(
                    &token,
                    &self.host,
                    &SessionDigest::of(parent),
                    GateSessionBinding {
                        revision: 0,
                        app_id: None
                    },
                    self.now
                )
                .await
                .unwrap()
        );
        token
    }

    async fn count(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM gateway_gate_sessions")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn parent_expiry_host_binding_and_cookie_table_separation() {
    let w = World::new().await;
    let parent = w.create_parent(1).await;
    let gate = w.gate(2, &parent).await;
    assert_eq!(
        w.gates.find_user(&gate, &w.host, None, w.now).await.unwrap(),
        Some(w.user)
    );
    assert_eq!(
        w.gates
            .find_user(&gate, &Hostname::parse("other.example.com").unwrap(), None, w.now)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        w.browser
            .find_user(&SessionToken::from_bytes([2; 32]), w.now)
            .await
            .unwrap(),
        None
    );
    let expiry = w.now + Duration::from_secs(40);
    assert_eq!(
        w.gates.find_user(&gate, &w.host, None, expiry).await.unwrap(),
        None
    );
    assert!(
        !w.gates
            .create(
                &SessionDigest::from_bytes([7; 32]),
                &w.host,
                &SessionDigest::of(&parent),
                GateSessionBinding {
                    revision: 0,
                    app_id: None
                },
                expiry
            )
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn logout_reset_and_account_deletion_cascade_gate_tokens() {
    let w = World::new().await;
    let parent = w.create_parent(1).await;
    w.gate(2, &parent).await;
    w.browser.delete(&parent).await.unwrap();
    assert_eq!(w.count().await, 0);

    w.gate(5, &w.create_parent(3).await).await;
    w.users.reset_password(w.user.id, "reset-fixture").await.unwrap();
    assert_eq!(w.count().await, 0);

    w.gate(7, &w.create_parent(4).await).await;
    assert!(w.users.delete(w.user.id).await.unwrap());
    assert_eq!(w.count().await, 0);
}

#[tokio::test]
async fn revoking_other_sessions_removes_only_their_gate_tokens() {
    let w = World::new().await;
    let keep = w.create_parent(1).await;
    let kept_gate = w.gate(3, &keep).await;
    let other = w.create_parent(2).await;
    let other_gate = w.gate(4, &other).await;
    let directory = SqliteSessionDirectory::new(w.pool.clone());
    assert_eq!(directory.revoke_others(w.user.id, &keep).await.unwrap(), 1);
    assert_eq!(w.count().await, 1);
    assert!(
        w.gates
            .find_user(&kept_gate, &w.host, None, w.now)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        w.gates
            .find_user(&other_gate, &w.host, None, w.now)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn overlapping_gate_sessions_are_bounded_and_sign_out_together() {
    let w = World::new().await;
    let parent = w.create_parent(1).await;
    let old = w.gate(2, &parent).await;
    for id in 3..6 {
        w.gate(id, &parent).await;
    }
    let latest = w.gate(6, &parent).await;
    assert_eq!(w.count().await, 4);
    assert_eq!(w.gates.find_user(&old, &w.host, None, w.now).await.unwrap(), None);
    w.gates.delete(&latest, &w.host).await.unwrap();
    assert_eq!(w.count().await, 0);
    assert!(w.browser.find_user(&parent, w.now).await.unwrap().is_some());
}
