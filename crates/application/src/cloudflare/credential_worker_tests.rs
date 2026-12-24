//! Credential lifecycle tests using an in-memory store and OAuth provider.

#![allow(clippy::unwrap_used)]

use std::sync::atomic::Ordering::Relaxed;

use lar_domain::cloudflare::{CloudflareCredential, CredentialKind};

use super::super::CredentialService;
use super::*;
#[path = "credential_worker_fixture.rs"]
mod fixture;
use fixture::{Fixture, grant};

const OLD: &str = "fixture-refresh-original";
const ROTATED: &str = "fixture-refresh-rotated";

async fn access(service: &CredentialService) -> String {
    service.token().await.unwrap().unwrap().expose().to_owned()
}

#[tokio::test]
async fn concurrent_callers_share_one_rotation() {
    let f = Fixture::new(299);
    let (service, _) = f.start();
    f.provider.pause.store(true, Relaxed);
    let first = tokio::spawn({
        let service = service.clone();
        async move { access(&service).await }
    });
    f.provider.entered.notified().await;
    let others = futures_util::future::join_all((0..8).map(|_| access(&service)));
    f.provider.resume.notify_one();
    assert!(others.await.iter().all(|token| token == "rotated-access.fixture"));
    assert_eq!(first.await.unwrap(), "rotated-access.fixture");
    assert_eq!(f.refreshes(), [OLD]);
}

#[tokio::test]
async fn dropped_request_still_saves_the_rotated_pair() {
    let f = Fixture::new(200);
    let (service, worker) = f.start();
    f.provider.pause.store(true, Relaxed);
    let caller = tokio::spawn({
        let service = service.clone();
        async move { access(&service).await }
    });
    f.provider.entered.notified().await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    f.provider.resume.notify_one();
    drop(service);
    worker.await.unwrap();
    let (restarted, _) = f.start();
    assert_eq!(access(&restarted).await, "rotated-access.fixture");
    assert_eq!(f.refreshes(), [OLD]);
}

#[tokio::test]
async fn failed_save_is_retried_before_any_further_rotation() {
    let f = Fixture::new(200);
    let (service, _) = f.start();
    f.store.fail_save.store(true, Relaxed);
    assert!(service.token().await.is_err());
    assert!(service.token().await.is_err());
    assert_eq!(f.refreshes(), [OLD]);
    f.store.fail_save.store(false, Relaxed);
    assert_eq!(access(&service).await, "rotated-access.fixture");
    assert_eq!(f.refreshes(), [OLD]);
    f.clock.0.store(4600, Relaxed);
    service.token().await.unwrap();
    assert_eq!(f.refreshes(), [OLD, ROTATED]);
}

#[tokio::test]
async fn invalid_old_refresh_notifies_once_even_after_restart() {
    let f = Fixture::new(200);
    f.provider.invalid.store(true, Relaxed);
    let (before, worker) = f.start();
    assert_eq!(access(&before).await, "original-access.fixture");
    drop(before);
    worker.await.unwrap();
    let (after, _) = f.start();
    assert!(after.status().await.unwrap().reconnect_needed);
    assert_eq!(after.token().await.unwrap_err().code(), Some(RECONNECT));
    assert_eq!(f.refreshes(), [OLD]);
    let events = f.notifications.0.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].code, RECONNECT);
}

#[tokio::test]
async fn refresh_without_a_new_refresh_token_keeps_the_previous_one() {
    let f = Fixture::new(20);
    f.provider.omit_refresh_token.store(true, Relaxed);
    let (service, worker) = f.start();
    assert_eq!(access(&service).await, "rotated-access.fixture");
    drop(service);
    worker.await.unwrap();
    let (restarted, _) = f.start();
    assert_eq!(access(&restarted).await, "rotated-access.fixture");
    f.clock.0.store(4600, Relaxed);
    assert_eq!(access(&restarted).await, "rotated-access.fixture");
    assert_eq!(f.refreshes(), [OLD, OLD]);
}

#[tokio::test]
async fn temporary_failure_uses_only_an_unexpired_bearer() {
    let f = Fixture::new(30);
    f.provider.network_failure.store(true, Relaxed);
    let (_service, mut worker) = f.parts();
    let started = Instant::now();
    assert_eq!(
        worker.token().await.unwrap().unwrap().expose(),
        "original-access.fixture"
    );
    let retry_after = worker.retry_after.unwrap();
    assert!(retry_after >= started + REFRESH_BACKOFF);

    f.clock.0.store(1029, Relaxed);
    assert_eq!(
        worker.token().await.unwrap().unwrap().expose(),
        "original-access.fixture"
    );
    for now in [1030, 998] {
        f.clock.0.store(now, Relaxed);
        assert_eq!(worker.token().await.unwrap_err().code(), unavailable().code());
        assert_eq!(worker.retry_after, Some(retry_after));
    }
    f.clock.0.store(90_000, Relaxed);
    assert_eq!(
        worker.keep_alive().await.unwrap_err().code(),
        unavailable().code()
    );
    assert_eq!(f.refreshes(), [OLD]);

    // Make the monotonic deadline elapse without waiting for the real timer.
    worker.retry_after = Some(Instant::now());
    f.clock.0.store(998, Relaxed);
    f.provider.network_failure.store(false, Relaxed);
    assert_eq!(
        worker.token().await.unwrap().unwrap().expose(),
        "rotated-access.fixture"
    );
    assert_eq!(f.refreshes(), [OLD, OLD]);
    assert!(worker.retry_after.is_none());
    assert!(!f.store.load().await.unwrap().status().reconnect_needed);
    assert!(f.notifications.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_unreadable_grant_can_be_replaced_or_removed_without_revocation() {
    let f = Fixture::new(200);
    let (service, _) = f.start();
    f.store.mark_unreadable();
    assert_eq!(service.token().await.unwrap_err().code(), Some(RECONNECT));
    let key = ApiToken::parse("synthetic-pasted-key-12345").unwrap();
    service.replace_key(&key).await.unwrap();
    assert_eq!(access(&service).await, key.expose());

    f.store.mark_unreadable();
    service.replace_grant(grant(OLD, 3600)).await.unwrap();
    assert_eq!(access(&service).await, "original-access.fixture");

    f.store.mark_unreadable();
    service.disconnect().await.unwrap();
    assert!(service.token().await.unwrap().is_none());
    assert!(f.refreshes().is_empty());
    assert!(f.revoked().is_empty());
}

#[tokio::test]
async fn a_database_load_failure_preserves_the_existing_grant() {
    let f = Fixture::new(3600);
    let (service, _) = f.start();
    let key = ApiToken::parse("synthetic-pasted-key-12345").unwrap();
    f.store.fail_load.store(true, Relaxed);
    assert!(service.replace_key(&key).await.is_err());
    assert!(service.replace_grant(grant(ROTATED, 3600)).await.is_err());
    assert!(service.disconnect().await.is_err());
    f.store.fail_load.store(false, Relaxed);
    assert_eq!(access(&service).await, "original-access.fixture");
    assert!(
        matches!(f.store.load().await.unwrap(), SavedCredential::OAuth(saved) if saved.refresh.expose() == OLD)
    );
    assert!(f.revoked().is_empty());
}

#[tokio::test]
async fn replacement_disconnect_and_keep_alive_are_serialized() {
    let f = Fixture::new(3600);
    let (service, _) = f.start();
    assert!(!service.keep_alive().await.unwrap());
    f.provider.revoke_failure.store(true, Relaxed);
    let key = ApiToken::parse("synthetic-pasted-key-12345").unwrap();
    service.replace_key(&key).await.unwrap();
    assert_eq!(access(&service).await, key.expose());
    assert_eq!(f.revoked(), [OLD]);
    service
        .replace_grant({
            let mut new = grant("fixture-refresh-next", 3600);
            new.obtained_at = f.clock.now();
            new
        })
        .await
        .unwrap();
    assert_eq!(service.status().await.unwrap().kind, CredentialKind::OAuth);
    f.clock.0.store(1000 + 86400, Relaxed);
    assert!(!service.keep_alive().await.unwrap());
    f.clock.0.store(1001 + 86400, Relaxed);
    assert!(service.keep_alive().await.unwrap());
    assert_eq!(f.refreshes(), ["fixture-refresh-next"]);
    service.disconnect().await.unwrap();
    service.disconnect().await.unwrap();
    assert!(service.token().await.unwrap().is_none());
    assert_eq!(f.revoked(), [OLD, ROTATED]);
}

#[tokio::test]
async fn forgetting_removes_a_grant_or_a_key_and_revokes_the_grant() {
    let f = Fixture::new(3600);
    let (service, _) = f.start();
    service.forget().await.unwrap();
    assert!(service.token().await.unwrap().is_none());
    assert_eq!(f.revoked(), [OLD]);
    let key = ApiToken::parse("synthetic-pasted-key-12345").unwrap();
    service.replace_key(&key).await.unwrap();
    service.forget().await.unwrap();
    assert!(service.token().await.unwrap().is_none());
    assert_eq!(f.revoked(), [OLD]);
}

#[tokio::test]
async fn keep_alive_never_contacts_cloudflare_without_a_sign_in() {
    let f = Fixture::new(0);
    let (service, _) = f.start();
    service.disconnect().await.unwrap();
    f.clock.0.store(1000 + 7 * 86400, Relaxed);
    assert!(!service.keep_alive().await.unwrap());
    let key = ApiToken::parse("synthetic-pasted-key-12345").unwrap();
    service.replace_key(&key).await.unwrap();
    assert!(!service.keep_alive().await.unwrap());
    assert!(f.refreshes().is_empty());
    // Only the removal of the original sign-in reached the provider.
    assert_eq!(f.revoked(), [OLD]);
}
