//! Custom address list, preview and edits through the authenticated API.

use super::*;
use crate::provider_fixture::DnsPause;

#[path = "names/hand_made.rs"]
mod hand_made;
#[path = "names/revalidation.rs"]
mod revalidation;
use lar_domain::apps::{AppId, AppSource, InstalledApp, WebScheme};
use lar_domain::cloudflare::{OAuthGrant, RefreshToken};
use std::sync::atomic::Ordering;
use std::time::Duration;

pub(super) const LABEL: &str = "/api/v1/cloudflare/app-addresses/notes/label";
pub(super) const LABEL_PREVIEW: &str = "/api/v1/cloudflare/app-addresses/notes/label/preview";
pub(super) const ENABLED: &str = "/api/v1/cloudflare/app-addresses/notes/enabled";
const RADIO_LABEL: &str = "/api/v1/cloudflare/app-addresses/radio/label";

fn install(w: &World, id: &str, port: Option<u16>, scheme: WebScheme) {
    w.apps.0.lock().unwrap().push(InstalledApp {
        id: AppId::parse(id).unwrap(),
        name: format!("App {id}"),
        icon: Some("https://example.com/icon.png".into()),
        web_port: port,
        web_path: "/".into(),
        web_scheme: scheme,
        source: AppSource::Custom,
        version: None,
        installed_at: SystemTime::UNIX_EPOCH,
        notes: Default::default(),
    });
}

async fn active(w: &World) -> axum::Router {
    let (app, _, _) = layers(w, Role::Admin, false);
    published(&app).await;
    let response = send_request(
        &app,
        request("PUT", Some(json!({"hostname":LAR,"confirmExposure":true}))),
    )
    .await;
    assert_eq!(response.0, StatusCode::NO_CONTENT, "{response:?}");
    app
}

async fn edit(app: &axum::Router, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    send_request(app, browser(Request::builder().uri(path).method(method), body)).await
}

fn row<'a>(body: &'a Value, id: &str) -> &'a Value {
    body["apps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["appId"] == id)
        .unwrap()
}

#[tokio::test]
async fn lists_every_app_and_previews_sets_toggles_and_restores_without_remote_mutations() {
    let w = world();
    install(&w, "notes", Some(8080), WebScheme::Http);
    install(&w, "tls", Some(8443), WebScheme::Https);
    install(&w, "worker", None, WebScheme::Http);
    let app = active(&w).await;
    let initial = send_request(&app, request("GET", None)).await.1;
    assert_eq!(
        row(&initial, "notes"),
        &json!({
            "appId": "notes", "name": "App notes", "icon": "https://example.com/icon.png",
            "state": "active", "hostname": "notes-lar.example.com", "custom": false, "label": null,
            "automaticHostname": "notes-lar.example.com", "reason": null, "ignoredLabel": null, "handMadeHostnames": []
        })
    );
    assert_eq!(row(&initial, "tls")["state"], "httpsOnly");
    assert_eq!(row(&initial, "worker")["state"], "noWebPage");
    let mut wildcard = rule("wildcard", 3000, 0);
    wildcard.hostname = Some("*.example.com".into());
    wildcard.service = "http://127.0.0.1:3000".into();
    w.api.1.lock().unwrap().push(wildcard);
    let before = w.api.0.lock().unwrap().clone();
    let name = Some(json!({"label":"TV"}));
    assert_eq!(
        edit(&app, "POST", LABEL_PREVIEW, name.clone()).await,
        (StatusCode::OK, json!({"hostname":"tv.example.com"}))
    );
    assert_eq!(send_request(&app, request("GET", None)).await.1, initial);
    assert_eq!(edit(&app, "PUT", LABEL, name).await.0, StatusCode::NO_CONTENT);
    let custom = send_request(&app, request("GET", None)).await.1;
    assert_eq!(row(&custom, "notes")["hostname"], "tv.example.com");
    assert_eq!(row(&custom, "notes")["label"], "tv");
    assert_eq!(row(&custom, "notes")["custom"], true);
    w.api.5.store(true, Ordering::Relaxed);
    for enabled in [false, true] {
        assert_eq!(
            edit(&app, "PUT", ENABLED, Some(json!({"enabled":enabled})))
                .await
                .0,
            StatusCode::NO_CONTENT
        );
        let listed = send_request(&app, request("GET", None)).await.1;
        assert_eq!(listed["handMadeKnown"], false);
        assert_eq!(
            row(&listed, "notes")["state"],
            if enabled { "active" } else { "off" }
        );
        assert_eq!(row(&listed, "notes")["label"], "tv");
    }
    assert_eq!(edit(&app, "DELETE", LABEL, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        row(&send_request(&app, request("GET", None)).await.1, "notes")["hostname"],
        "notes-lar.example.com"
    );
    assert_eq!(*w.api.0.lock().unwrap(), before);
}

#[tokio::test]
async fn returns_distinct_local_dns_tunnel_credential_and_page_errors() {
    let w = world();
    install(&w, "notes", Some(8080), WebScheme::Http);
    install(&w, "radio", Some(8081), WebScheme::Http);
    install(&w, "worker", None, WebScheme::Http);
    let (off, _, _) = layers(&w, Role::Admin, false);
    assert_eq!(
        edit(&off, "PUT", LABEL, Some(json!({"label":"tv"}))).await.1["code"],
        "app_address_feature_off"
    );
    let app = active(&w).await;
    let radio_enabled = "/api/v1/cloudflare/app-addresses/radio/enabled";
    assert_eq!(
        edit(&app, "PUT", radio_enabled, Some(json!({"enabled":false})))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    for (path, label, code) in [
        (LABEL, "tv_name", "app_address_label_invalid"),
        (LABEL, "www", "app_address_label_reserved"),
        (LABEL, "radio-lar", "app_address_taken"),
        (
            "/api/v1/cloudflare/app-addresses/worker/label",
            "tv",
            "app_address_no_http_page",
        ),
    ] {
        assert_eq!(
            edit(&app, "PUT", path, Some(json!({"label":label}))).await.1["code"],
            code
        );
    }
    w.api.4.lock().unwrap().push("tv.example.com".into());
    assert_eq!(
        edit(&app, "PUT", LABEL, Some(json!({"label":"tv"}))).await.1["code"],
        "app_address_dns_taken"
    );
    w.api.4.lock().unwrap().clear();
    w.api.1.lock().unwrap().push(rule("tv", 8082, 1));
    assert_eq!(
        edit(&app, "PUT", LABEL, Some(json!({"label":"tv"}))).await.1["code"],
        "app_address_tunnel_taken"
    );
    w.api.1.lock().unwrap().clear();
    w.api.5.store(true, Ordering::Relaxed);
    assert_eq!(
        edit(&app, "PUT", LABEL, Some(json!({"label":"tv"}))).await.1["code"],
        "app_address_cannot_check"
    );
    w.api.5.store(false, Ordering::Relaxed);
    assert_eq!(
        edit(&app, "PUT", RADIO_LABEL, Some(json!({"label":"tv"})))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        edit(&app, "PUT", LABEL, Some(json!({"label":"tv"}))).await.1["code"],
        "app_address_taken"
    );
    w.credential
        .replace_grant(OAuthGrant {
            access: ApiToken::from_grant(oauth::ACCESS).unwrap(),
            refresh: RefreshToken::parse(oauth::REFRESH).unwrap(),
            obtained_at: SystemTime::UNIX_EPOCH + Duration::from_secs(100),
            expires_at: SystemTime::UNIX_EPOCH + Duration::from_secs(3700),
            reconnect_needed: true,
        })
        .await
        .unwrap();
    w.credential.disconnect().await.unwrap();
    assert_eq!(
        edit(&app, "PUT", LABEL, Some(json!({"label":"free"}))).await.1["code"],
        "app_address_cannot_check"
    );
}

#[tokio::test]
async fn a_pending_cloudflare_check_revalidates_local_changes_before_saving() {
    let w = world();
    install(&w, "notes", Some(8080), WebScheme::Http);
    install(&w, "radio", Some(8081), WebScheme::Http);
    let app = active(&w).await;
    let pause = Arc::new(DnsPause::default());
    *w.api.6.lock().unwrap() = Some(pause.clone());
    let slow = edit(&app, "PUT", LABEL, Some(json!({"label":"tv"})));
    let competitor = async {
        pause.entered.notified().await;
        let response = edit(&app, "PUT", RADIO_LABEL, Some(json!({"label":"tv"}))).await;
        pause.resume.notify_one();
        response
    };
    let (loser, winner) = tokio::join!(slow, competitor);
    assert_eq!(winner.0, StatusCode::NO_CONTENT);
    assert_eq!(loser.1["code"], "app_address_taken");
}

fn rule(label: &str, port: u16, position: usize) -> IngressRule {
    let service = format!("http://192.168.0.2:{port}");
    let hostname = format!("{label}.example.com");
    IngressRule {
        hostname: Some(hostname.clone()),
        service: service.clone(),
        rewrites_host: false,
        snapshot: IngressSnapshot {
            position,
            original: format!(
                r#"{{"hostname":"{hostname}","service":"{service}","originRequest":{{"access":{{"required":true,"teamName":"example","audTag":["fixture-{position}"]}}}}}}"#
            ),
        },
    }
}

#[tokio::test]
async fn six_cloudflare_access_rules_stay_byte_for_byte_after_every_operation() {
    let w = world();
    install(&w, "notes", Some(8080), WebScheme::Http);
    let rules: Vec<_> = (0..6)
        .map(|i| {
            install(&w, &format!("manual-{i}"), Some(8090 + i as u16), WebScheme::Http);
            rule(&format!("manual-{i}"), 8090 + i as u16, i)
        })
        .collect();
    *w.api.1.lock().unwrap() = rules.clone();
    let app = active(&w).await;
    let listing = send_request(&app, request("GET", None)).await.1;
    assert_eq!(listing["handMadeKnown"], true);
    for i in 0..6 {
        let app = row(&listing, &format!("manual-{i}"));
        assert_eq!(app["state"], "active");
        assert_eq!(app["hostname"], format!("manual-{i}-lar.example.com"));
        assert_eq!(
            app["handMadeHostnames"],
            json!([format!("manual-{i}.example.com")])
        );
    }
    for (method, path, body) in [
        ("POST", LABEL_PREVIEW, Some(json!({"label":"tv"}))),
        ("PUT", LABEL, Some(json!({"label":"tv"}))),
        ("PUT", ENABLED, Some(json!({"enabled":false}))),
        ("PUT", ENABLED, Some(json!({"enabled":true}))),
        ("DELETE", LABEL, None),
        ("DELETE", PATH, None),
        ("PUT", PATH, Some(json!({"hostname":LAR,"confirmExposure":true}))),
    ] {
        assert!(
            edit(&app, method, path, body).await.0.is_success(),
            "{method} {path}"
        );
        let current = w.api.1.lock().unwrap();
        assert_eq!(&current[..6], rules.as_slice());
        for (current, expected) in current.iter().zip(&rules) {
            assert_eq!(
                current.snapshot.original.as_bytes(),
                expected.snapshot.original.as_bytes()
            );
        }
    }
}
