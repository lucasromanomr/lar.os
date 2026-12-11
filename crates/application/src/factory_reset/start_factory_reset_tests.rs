use std::sync::Arc;
use std::sync::atomic::Ordering;

use lar_domain::DomainError;
use lar_domain::auth::{User, UserRepository, Username};

use super::fakes::{Compose, Restart, Stager};
use super::{FactoryReset, FactoryResetPorts};
use crate::apps::fakes::{Repo, app};
use crate::auth::fakes::{Fakes, PlainHasher};

struct Setup {
    reset: FactoryReset,
    user: User,
    compose: Arc<Compose>,
    stager: Arc<Stager>,
    restart: Arc<Restart>,
}

async fn setup(compose: Compose, stager: Stager) -> Setup {
    let auth = Fakes::with_user("lucas", "correct horse").await;
    let name = Username::parse("lucas").unwrap();
    let user = auth.users.find_credentials(&name).await.unwrap().unwrap().user;
    let compose = Arc::new(compose);
    let stager = Arc::new(stager);
    let restart = Arc::new(Restart::default());
    let reset = FactoryReset::new(FactoryResetPorts {
        users: auth.users.clone(),
        hasher: Arc::new(PlainHasher),
        apps: Arc::new(Repo(vec![app("web"), app("db")])),
        compose: compose.clone(),
        stager: stager.clone(),
        restart: restart.clone(),
    });
    Setup {
        reset,
        user,
        compose,
        stager,
        restart,
    }
}

#[tokio::test]
async fn a_wrong_password_changes_nothing() {
    let s = setup(Compose::default(), Stager::default()).await;
    let err = s.reset.execute(&s.user, "wrong password").await.unwrap_err();
    assert_eq!(err.code(), Some("factory_reset_wrong_password"));
    assert_eq!(s.stager.staged.load(Ordering::SeqCst), 0);
    assert!(s.compose.downs.lock().unwrap().is_empty());
    assert_eq!(s.restart.0.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn stages_then_stops_every_app_and_restarts() {
    let s = setup(Compose::default(), Stager::default()).await;
    let pending = s.reset.execute(&s.user, "correct horse").await.unwrap();
    assert_eq!(pending.backup().as_str(), "factory-reset-test");
    assert_eq!(s.stager.staged.load(Ordering::SeqCst), 1);
    assert_eq!(s.restart.0.load(Ordering::SeqCst), 0, "nothing runs before run()");
    pending.run().await;
    assert_eq!(*s.compose.downs.lock().unwrap(), ["lar-web", "lar-db"]);
    assert_eq!(s.restart.0.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_app_that_will_not_stop_does_not_stop_the_reset() {
    let compose = Compose {
        fail: Some("lar-web"),
        ..Default::default()
    };
    let s = setup(compose, Stager::default()).await;
    s.reset
        .execute(&s.user, "correct horse")
        .await
        .unwrap()
        .run()
        .await;
    assert_eq!(*s.compose.downs.lock().unwrap(), ["lar-web", "lar-db"]);
    assert_eq!(s.restart.0.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn only_one_reset_at_a_time() {
    let s = setup(Compose::default(), Stager::default()).await;
    let _pending = s.reset.execute(&s.user, "correct horse").await.unwrap();
    let err = s.reset.execute(&s.user, "correct horse").await.unwrap_err();
    assert_eq!(err.code(), Some("factory_reset_running"));
    assert_eq!(s.stager.staged.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_failed_staging_can_be_retried() {
    let s = setup(
        Compose::default(),
        Stager {
            fail: true,
            ..Default::default()
        },
    )
    .await;
    let err = s.reset.execute(&s.user, "correct horse").await.unwrap_err();
    assert!(matches!(err, DomainError::External { .. }), "{err:?}");
    let err = s.reset.execute(&s.user, "correct horse").await.unwrap_err();
    assert!(
        matches!(err, DomainError::External { .. }),
        "not stuck as running: {err:?}"
    );
}
