//! Account discovery and credential preconditions.

use lar_domain::cloudflare::{CloudflareCredential, TunnelStore};

use super::connect_fake::{account, zone};
use super::connect_tests::{replacement, world};
use super::{ConnectOutcome, ConnectRequest};

#[tokio::test]
async fn offers_deduplicated_accounts_and_checks_zones_for_the_selected_account() {
    let w = world();
    *w.admin.zones.lock().unwrap() = vec![
        zone(Some("acc"), true),
        zone(Some("acc"), true),
        zone(Some("second"), true),
        zone(Some("inactive"), false),
    ];
    let request = ConnectRequest {
        api_token: Some(replacement()),
        ..Default::default()
    };
    let ConnectOutcome::ChooseAccount(accounts) = w.connect.execute(request).await.unwrap() else {
        panic!("expected an account choice")
    };
    assert_eq!(accounts, [account("acc"), account("second")]);
    assert_eq!(w.credential.token().await.unwrap(), Some(replacement()));
    let invalid = ConnectRequest {
        account_id: Some("inactive".into()),
        ..Default::default()
    };
    assert_eq!(
        w.connect.execute(invalid).await.unwrap_err().code(),
        Some("cloudflare_account_unknown")
    );

    *w.admin.zones.lock().unwrap() = vec![zone(None, true)];
    *w.admin.accounts.lock().unwrap() = vec![account("acc")];
    w.admin.calls.lock().unwrap().clear();
    w.connect.execute(ConnectRequest::default()).await.unwrap();
    assert_eq!(
        &w.admin.calls.lock().unwrap()[..4],
        ["zones", "accounts", "zones acc", "dns"]
    );
}

#[tokio::test]
async fn chooses_the_requested_account_after_offering_several() {
    let w = world();
    *w.admin.zones.lock().unwrap() = vec![zone(Some("other"), true), zone(Some("acc"), true)];
    let ConnectOutcome::ChooseAccount(accounts) = w.connect.execute(ConnectRequest::default()).await.unwrap()
    else {
        panic!("expected an account choice");
    };
    assert_eq!(accounts, [account("other"), account("acc")]);

    // The fake Cloudflare connector token belongs to "acc", the second account.
    let request = ConnectRequest {
        account_id: Some(accounts[1].id.clone()),
        ..Default::default()
    };
    assert!(matches!(
        w.connect.execute(request).await.unwrap(),
        ConnectOutcome::Connected
    ));
    assert_eq!(w.store.load().await.unwrap().unwrap().account_id(), "acc");
}

#[tokio::test]
async fn rejects_missing_active_zone_account_or_credential() {
    let w = world();
    *w.admin.zones.lock().unwrap() = vec![zone(None, false)];
    assert_eq!(
        w.connect
            .execute(ConnectRequest::default())
            .await
            .unwrap_err()
            .code(),
        Some("cloudflare_no_active_zone")
    );
    *w.admin.zones.lock().unwrap() = vec![zone(None, true)];
    assert_eq!(
        w.connect
            .execute(ConnectRequest::default())
            .await
            .unwrap_err()
            .code(),
        Some("cloudflare_no_account")
    );
    *w.credential.0.lock().unwrap() = None;
    w.admin.calls.lock().unwrap().clear();
    assert_eq!(
        w.connect
            .execute(ConnectRequest::default())
            .await
            .unwrap_err()
            .code(),
        Some("cloudflare_token_missing")
    );
    assert!(w.admin.calls.lock().unwrap().is_empty());
}
