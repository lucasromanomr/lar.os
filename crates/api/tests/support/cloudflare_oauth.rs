//! OAuth behavior through the Cloudflare routes.

use axum::{Extension, middleware};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use lar_domain::api_tokens::{ApiTokenGrant, ApiTokenScope};
use lar_domain::auth::Role;
use std::sync::atomic::Ordering;

use super::*;

#[path = "cloudflare_oauth_fixture.rs"]
mod fixture;
use fixture::ISSUER;
pub(super) use fixture::{ACCESS, REFRESH};
pub(super) use fixture::{DISCOVERY_FAILURE, Provider, WRONG_ACCOUNT, credentials, state};

const ORIGIN: &str = "https://home.example.com";
const START: &str = "/api/v1/cloudflare/oauth/start";
const FINISH: &str = "/api/v1/cloudflare/oauth/finish";
const DELETE: &str = "/api/v1/cloudflare/oauth";

async fn post(app: &axum::Router, path: &str, body: Value, session: u8) -> (StatusCode, Value) {
    let req = Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header(
            header::COOKIE,
            format!("lar_session={}", URL_SAFE_NO_PAD.encode([session; 32])),
        )
        .header(header::HOST, "home.example.com")
        .header(header::ORIGIN, ORIGIN)
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap())
}

async fn pending(app: &axum::Router) -> String {
    let (status, response) = post(app, START, json!({"returnTo": ORIGIN}), 1).await;
    assert_eq!(status, StatusCode::OK);
    let url = response["authorizationUrl"].as_str().unwrap();
    url.split_once("&state=").unwrap().1.to_owned()
}

#[tokio::test]
async fn wrong_account_keeps_key_and_rejected_grants_are_revoked() {
    let w = world_with_oauth(true);
    send(&w.app, "PUT", Some(json!({"token":TOKEN}))).await;
    for (code, expected) in [
        ("missing-scope", "cloudflare_oauth_missing_scope"),
        ("missing-refresh", "cloudflare_oauth_missing_scope"),
        ("wrong-account", "cloudflare_tunnel_unreadable"),
    ] {
        let state = pending(&w.app).await;
        let (status, body) = post(&w.app, FINISH, json!({"state":state, "code":code}), 1).await;
        let expected_status = if code == "wrong-account" {
            StatusCode::FORBIDDEN
        } else {
            StatusCode::BAD_REQUEST
        };
        assert_eq!(status, expected_status);
        assert_eq!(body["code"], expected);
        assert!(!body.to_string().contains(WRONG_ACCOUNT));
    }
    let (_, body) = send(&w.app, "GET", None).await;
    let view: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(view["credential"], "apiKey");
    assert_eq!(view["oauthAvailable"], true);
    assert_eq!(w.oauth.revoked.load(Ordering::Relaxed), 3);
}

#[tokio::test]
async fn a_scope_list_without_offline_access_is_accepted_with_a_refresh_token() {
    let w = world_with_oauth(true);
    send(&w.app, "PUT", Some(json!({"token":TOKEN}))).await;
    let state = pending(&w.app).await;
    let (status, response) = post(
        &w.app,
        FINISH,
        json!({"state":state, "code":"no-offline-scope"}),
        1,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response["tunnel"]["credential"], "oauth");
    assert_eq!(w.oauth.revoked.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn finish_is_session_bound_and_disconnect_leaves_the_connector() {
    let w = world_with_oauth(true);
    send(&w.app, "PUT", Some(json!({"token":TOKEN}))).await;
    let state = pending(&w.app).await;
    let body = json!({"state":state, "code":"synthetic-code", "iss":ISSUER});
    assert_eq!(
        post(&w.app, FINISH, body.clone(), 2).await.1["code"],
        "cloudflare_oauth_wrong_state"
    );
    let (status, response) = post(&w.app, FINISH, body.clone(), 1).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(response["kind"], "connected");
    assert_eq!(response["tunnel"]["credential"], "oauth");
    for secret in [TOKEN, ACCESS, REFRESH, &state, "synthetic-code"] {
        assert!(!response.to_string().contains(secret));
    }
    assert_eq!(
        post(&w.app, FINISH, body, 1).await.1["code"],
        "cloudflare_oauth_wrong_state"
    );
    for _ in 0..2 {
        assert_eq!(
            call(&w.app, "DELETE", DELETE, None).await.0,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(w.oauth.revoked.load(Ordering::Relaxed), 1);
    assert!(w.connector.0.lock().unwrap().is_some());
    let (_, overview) = send(&w.app, "GET", None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&overview).unwrap()["credential"],
        "none"
    );
}

#[tokio::test]
async fn denied_bad_issuer_and_malformed_json_do_not_call_cloudflare() {
    let w = world_with_oauth(true);
    for (fields, expected) in [
        (json!({"error":"access_denied"}), "cloudflare_oauth_denied"),
        (json!({"error":"raw-provider-text"}), "cloudflare_oauth_refused"),
        (
            json!({"code":"synthetic-code","iss":"https://wrong.example.com"}),
            "cloudflare_oauth_refused",
        ),
    ] {
        let mut fields = fields;
        fields["state"] = pending(&w.app).await.into();
        let (_, response) = post(&w.app, FINISH, fields.clone(), 1).await;
        assert_eq!(response["code"], expected);
        for secret in [
            "raw-provider-text",
            "synthetic-code",
            "https://wrong.example.com",
            fields["state"].as_str().unwrap(),
        ] {
            assert!(!response.to_string().contains(secret));
        }
        assert_eq!(
            post(&w.app, FINISH, fields, 1).await.1["code"],
            "cloudflare_oauth_wrong_state"
        );
    }
    let (_, response) = post(
        &w.app,
        FINISH,
        json!({"code": "secret-in-rejection", "state": ["not-a-string"]}),
        1,
    )
    .await;
    assert!(!response.to_string().contains("secret-in-rejection"));
    assert_eq!(w.oauth.exchanged.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn oauth_is_disabled_without_a_client_and_closed_to_tokens_and_members() {
    let w = world();
    assert_eq!(
        post(&w.app, START, json!({"returnTo": ORIGIN}), 1).await.1["code"],
        "cloudflare_oauth_unavailable"
    );
    let member = User {
        id: 2,
        username: Username::parse("member").unwrap(),
        role: Role::Member,
    };
    let app = w
        .app
        .clone()
        .route_layer(middleware::from_fn(lar_api::auth::limit_members))
        .layer(Extension(member));
    assert_eq!(
        post(&app, START, json!({"returnTo":ORIGIN}), 1).await.0,
        StatusCode::FORBIDDEN
    );
    let app = w
        .app
        .clone()
        .route_layer(middleware::from_fn(lar_api::api_tokens::limit_tokens))
        .layer(Extension(ApiTokenGrant {
            token_id: 1,
            scope: ApiTokenScope::Act,
            options: Default::default(),
        }));
    assert_eq!(
        post(&app, FINISH, json!({"state":"fixture"}), 1).await.1["code"],
        "api_token_area_closed"
    );
    assert_eq!(call(&app, "DELETE", DELETE, None).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_grant_survives_connection_failure_and_a_pasted_key_can_replace_it() {
    let w = world_with_oauth(true);
    let state = pending(&w.app).await;
    let (status, _) = post(
        &w.app,
        FINISH,
        json!({"state":state, "code":"discovery-failure"}),
        1,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (_, body) = send(&w.app, "GET", None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["credential"],
        "oauth"
    );
    let (status, _) = call(
        &w.app,
        "POST",
        "/api/v1/cloudflare/connect",
        Some(json!({
            "apiToken": "synthetic-replacement-key",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = send(&w.app, "GET", None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["credential"],
        "apiKey"
    );
    assert_eq!(w.oauth.revoked.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn overview_survives_reconnect_needed() {
    let w = world_with_oauth(true);
    send(&w.app, "PUT", Some(json!({"token": TOKEN}))).await;
    let state = pending(&w.app).await;
    let (status, _) = post(
        &w.app,
        FINISH,
        json!({"state": state, "code": "invalid-refresh"}),
        1,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = send(&w.app, "GET", None).await;
    assert_eq!(status, StatusCode::OK);
    let info = serde_json::from_str::<Value>(&body).unwrap();
    assert_eq!(info["credential"], "oauth");
    assert_eq!(info["reconnectNeeded"], true);
    assert_eq!(info["apiTokenConfigured"], true);
    assert_eq!(info["connector"], "running");
    assert!(info["connections"].is_null());
}
