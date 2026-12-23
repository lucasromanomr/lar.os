//! Automatic app addresses use the server's shared Cloudflare credential.

use std::time::Duration;

use lar_application::certificates::GetAcmeSettings;
use lar_domain::apps::{AppId, AppSource, InstalledApp, WebScheme};
use lar_domain::certificates::{AcmeSettings, AcmeSettingsStore};
use lar_domain::cloudflare::{OAuthGrant, RefreshToken};

use super::*;

struct NoAcmeSettings;

#[async_trait]
impl AcmeSettingsStore for NoAcmeSettings {
    async fn load(&self) -> Result<Option<AcmeSettings>, DomainError> {
        Ok(None)
    }

    async fn save(&self, _: &AcmeSettings) -> Result<(), DomainError> {
        unreachable!("these tests only read certificate settings")
    }
}

fn grant(reconnect_needed: bool) -> OAuthGrant {
    OAuthGrant {
        access: ApiToken::from_grant(oauth::ACCESS).unwrap(),
        refresh: RefreshToken::parse(oauth::REFRESH).unwrap(),
        obtained_at: SystemTime::UNIX_EPOCH + Duration::from_secs(100),
        expires_at: SystemTime::UNIX_EPOCH + Duration::from_secs(3700),
        reconnect_needed,
    }
}

#[tokio::test]
async fn reports_saved_and_usable_credentials_separately() {
    for (saved, kind, missing, reconnect) in [
        (SavedCredential::None, "none", true, false),
        (saved_key(), "apiKey", false, false),
        (SavedCredential::OAuth(grant(false)), "oauth", false, false),
        (SavedCredential::OAuth(grant(true)), "oauth", true, true),
    ] {
        let w = world_with_options(false, true, saved);
        assert_eq!(
            send(&w.app, "PUT", Some(json!({"token": TOKEN}))).await.0,
            StatusCode::OK
        );
        let (status, tunnel) = send_request(
            &w.app,
            Request::get("/api/v1/cloudflare/tunnel")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(tunnel["apiTokenConfigured"], kind != "none");
        assert_eq!(tunnel["credential"], kind);
        assert_eq!(tunnel["reconnectNeeded"], reconnect);
        let acme = GetAcmeSettings::new(Arc::new(NoAcmeSettings), w.credential.clone())
            .execute()
            .await
            .unwrap();
        assert_eq!(acme.cloudflare_token_saved, kind != "none");

        let (status, setup) = send_request(&w.app, browser(Request::get(SETUP), None)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(setup["missingToken"], missing);
        assert_eq!(setup["missingTunnel"], false);
        assert_eq!(setup["zones"].as_array().unwrap().is_empty(), missing);
        assert_eq!(send_request(&w.app, request("GET", None)).await.0, StatusCode::OK);
        if kind == "oauth" && !reconnect {
            assert_eq!(*w.api.3.lock().unwrap(), vec![grant(false).access; 5]);
        } else if missing {
            assert!(w.api.3.lock().unwrap().is_empty());
        }
    }
}

#[tokio::test]
async fn reconnect_keeps_saved_app_addresses_readable_and_blocks_changes() {
    let w = world_with_options(false, true, SavedCredential::OAuth(grant(false)));
    let id = AppId::parse("notes").unwrap();
    w.apps.0.lock().unwrap().push(InstalledApp {
        source: AppSource::Store {
            store_id: id.to_string(),
        },
        id,
        name: "Notes".into(),
        icon: None,
        web_port: Some(8080),
        web_path: "/".into(),
        web_scheme: WebScheme::Http,
        version: None,
        installed_at: SystemTime::UNIX_EPOCH,
        notes: Default::default(),
    });
    published(&w.app).await;
    let body = json!({"hostname": LAR, "confirmExposure": true});
    assert_eq!(
        send_request(&w.app, request("PUT", Some(body.clone()))).await.0,
        StatusCode::NO_CONTENT
    );
    let (status, before) = send_request(&w.app, request("GET", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        before["addresses"],
        json!([{"appId": "notes", "hostname": "notes-lar.example.com"}])
    );

    w.credential.replace_grant(grant(true)).await.unwrap();
    let (status, after) = send_request(&w.app, request("GET", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(before["handMadeKnown"], true);
    assert_eq!(after["handMadeKnown"], false);
    assert_eq!(after["addresses"], before["addresses"]);
    assert_eq!(after["apps"], before["apps"]);
    let (status, setup) = send_request(&w.app, browser(Request::get(SETUP), None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(setup["missingToken"], true);
    for (method, body) in [("PUT", Some(body)), ("DELETE", None)] {
        let (status, error) = send_request(&w.app, request(method, body)).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(error["code"], "cloudflare_reconnect_needed");
    }
}

#[tokio::test]
async fn discovery_still_reports_temporary_refresh_failures() {
    let mut expired = grant(false);
    expired.expires_at = expired.obtained_at;
    let w = world_with_options(false, true, SavedCredential::OAuth(expired));
    let (status, error) = send_request(&w.app, browser(Request::get(SETUP), None)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(error["code"], "cloudflare_oauth_unavailable");
    let (status, list) = send_request(&w.app, browser(Request::get(PATH), None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["apps"], json!([]));
    assert!(w.api.3.lock().unwrap().is_empty());
}
