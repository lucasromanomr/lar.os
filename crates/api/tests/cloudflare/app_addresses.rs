//! App-address settings behind the same role, trial and token gates as the server.

#[path = "app_addresses/oauth.rs"]
mod credential;
#[path = "app_addresses/fixture.rs"]
mod fixture;

use super::*;
use fixture::{body_with, browser, layers, published, request, send_request};
use lar_api::{approvals, gateway::CloudflareRequest};
use lar_application::api_tokens::NewTokenRequest;
use lar_domain::api_tokens::{ApiTokenLifetime, ApiTokenName, ApiTokenScope};
use lar_domain::auth::Role;

const PATH: &str = "/api/v1/cloudflare/app-addresses";
const SETUP: &str = "/api/v1/cloudflare/app-addresses/setup";
const PREVIEW: &str =
    "/api/v1/cloudflare/app-addresses/setup/preview?hostname=lar.example.com&zone=example.com";
const LAR: &str = "lar.example.com";

#[tokio::test]
async fn members_cannot_read_or_change_app_addresses() {
    let w = world();
    let (app, _, _) = layers(&w, Role::Member, false);
    for method in ["GET", "PUT", "DELETE"] {
        let (status, json) = send_request(
            &app,
            request(method, Some(json!({"hostname": LAR, "confirmExposure":true}))),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(json["code"], "forbidden");
    }
    for path in [SETUP, PREVIEW] {
        let (status, body) = send_request(&app, browser(Request::get(path), None)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }
    assert!(w.api.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn trial_middleware_allows_read_and_refuses_both_writes() {
    // Keep the use-case trial flag off to verify that the real middleware rejects the writes.
    let w = world_with_trial(false);
    let (app, _, _) = layers(&w, Role::Admin, true);
    assert_eq!(send_request(&app, request("GET", None)).await.0, StatusCode::OK);
    assert_eq!(
        send_request(&app, browser(Request::get(SETUP), None)).await.0,
        StatusCode::OK
    );
    for method in ["PUT", "DELETE"] {
        let (status, body) = send_request(
            &app,
            request(
                method,
                Some(json!({"hostname": LAR,"confirmExposure":true,"createName":true})),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["code"], "trial_mode");
    }
    assert!(w.api.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn setup_and_preview_are_read_only_until_activation_is_confirmed() {
    let w = world();
    let (app, _, _) = layers(&w, Role::Admin, false);
    let (status, waiting) = send_request(&app, browser(Request::get(SETUP), None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        waiting,
        json!({"missingTunnel":true,"missingToken":false,"zones":[]})
    );
    let (status, _) = send_request(
        &app,
        browser(
            Request::put("/api/v1/cloudflare/tunnel"),
            Some(json!({"token":TOKEN})),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, setup) = send_request(&app, browser(Request::get(SETUP), None)).await;
    assert_eq!(
        setup["zones"],
        json!([{"zone":"example.com", "supported":true, "proposal":{"kind":"new","hostname":"laros.example.com"}}])
    );
    let (status, preview) = send_request(&app, browser(Request::get(PREVIEW), None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        preview[0],
        json!({"appId":"notes","hostname":"notes-lar.example.com","sample":true})
    );
    assert_eq!(preview.as_array().unwrap().len(), 3);
    let (status, refusal) = send_request(
        &app,
        request("PUT", Some(json!({"hostname":LAR, "createName":true}))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(refusal["code"], "app_addresses_confirmation_required");
    assert!(w.api.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn published_name_requires_exposure_consent_and_can_be_enabled_and_disabled() {
    let w = world();
    let (app, _, _) = layers(&w, Role::Admin, false);
    published(&app).await;
    let (_, body) = send_request(&app, request("PUT", Some(json!({"hostname": LAR})))).await;
    assert_eq!(body["code"], "app_addresses_confirmation_required");
    let (status, _) = send_request(
        &app,
        request("PUT", Some(json!({"hostname": LAR, "confirmExposure":true}))),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, enabled) = send_request(&app, request("GET", None)).await;
    assert_eq!(enabled["enabled"], true);
    assert_eq!(enabled["chosen"], LAR);
    assert_eq!(
        send_request(&app, request("DELETE", None)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(send_request(&app, request("GET", None)).await.1["enabled"], false);
}

#[tokio::test]
async fn hand_made_choice_requires_separate_adoption_consent() {
    let w = world();
    let (app, _, _) = layers(&w, Role::Admin, false);
    let service = "http://192.168.0.2:3000";
    w.api.1.lock().unwrap().push(IngressRule {
        hostname: Some(LAR.into()),
        service: service.into(),
        rewrites_host: false,
        snapshot: IngressSnapshot {
            position: 0,
            original: "fixture".into(),
        },
    });
    send_request(
        &app,
        browser(
            Request::put("/api/v1/cloudflare/tunnel"),
            Some(json!({"token": TOKEN})),
        ),
    )
    .await;
    let (_, body) = send_request(&app, request("GET", None)).await;
    assert_eq!(
        body["choices"],
        json!([{"hostname": LAR, "handMade": true, "service": service}])
    );
    let (_, body) = send_request(
        &app,
        request("PUT", Some(json!({"hostname": LAR,"confirmExposure":true}))),
    )
    .await;
    assert_eq!(body["code"], "app_addresses_adoption_confirmation_required");
    assert_eq!(w.api.1.lock().unwrap()[0].service, service);
    let (status, _) = send_request(
        &app,
        request(
            "PUT",
            Some(json!({
                "hostname":LAR,"confirmExposure":true,"confirmAdoption":true
            })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(w.api.1.lock().unwrap()[0].service, "http://127.0.0.1:3000");
}

#[tokio::test]
async fn only_the_extension_establishes_tunnel_provenance_and_host_can_refuse() {
    let w = world();
    let (app, _, _) = layers(&w, Role::Admin, false);
    published(&app).await;
    let other = "other.example.com";
    let consent = json!({"hostname":LAR,"confirmExposure":true});
    let mut tunnel = request("PUT", Some(consent.clone()));
    tunnel.extensions_mut().insert(CloudflareRequest {
        host: Hostname::parse(other).unwrap(),
        https: true,
    });
    let (status, body) = send_request(&app, tunnel).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "app_addresses_use_chosen_name");

    w.api.1.lock().unwrap().push(IngressRule {
        hostname: Some(other.into()),
        service: "http://192.168.0.2:3000".into(),
        rewrites_host: false,
        snapshot: IngressSnapshot {
            position: 0,
            original: "fixture".into(),
        },
    });
    let raw = browser(Request::put(PATH).header(header::HOST, other), Some(consent));
    let (status, body) = send_request(&app, raw).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "app_addresses_use_chosen_name");
    assert_eq!(body["params"]["host"], other);
    assert_eq!(send_request(&app, request("GET", None)).await.1["enabled"], false);
}

#[tokio::test]
async fn token_changes_use_real_scope_checks_and_require_approval() {
    let w = world();
    let (app, tokens, _) = layers(&w, Role::Admin, false);
    let (status, _) = send_request(
        &app,
        browser(
            Request::put("/api/v1/cloudflare/tunnel"),
            Some(json!({"token":TOKEN})),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let make = |name, scope| {
        tokens.create.execute(
            1,
            NewTokenRequest {
                name: ApiTokenName::parse(name).unwrap(),
                scope,
                options: Default::default(),
                lifetime: ApiTokenLifetime::days(None).unwrap(),
            },
        )
    };
    let read = make("read", ApiTokenScope::Read).await.unwrap();
    let act = make("act", ApiTokenScope::Act).await.unwrap();
    let write = |method, secret: &str, approval: Option<i64>| {
        let req = Request::builder()
            .uri(PATH)
            .method(method)
            .header(header::AUTHORIZATION, format!("Bearer {secret}"))
            .header(header::HOST, LAR);
        let req = if let Some(id) = approval {
            req.header(approvals::APPROVAL_HEADER, id)
        } else {
            req
        };
        body_with(
            req,
            (method == "PUT").then(|| json!({"hostname": LAR, "confirmExposure": true, "createName": true})),
        )
    };
    let read_secret = read.secret.reveal();
    let act_secret = act.secret.reveal();
    assert_eq!(
        send_request(&app, write("GET", &read_secret, None)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        send_request(&app, write("PUT", &read_secret, None)).await.1["code"],
        "api_token_read_only"
    );
    for method in ["PUT", "DELETE"] {
        let (status, pending) = send_request(&app, write(method, &act_secret, None)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(pending["code"], "approval_pending");
        if method == "PUT" {
            assert!(w.api.0.lock().unwrap().is_empty());
        }
        let id: i64 = pending["params"]["id"].as_str().unwrap().parse().unwrap();
        let path = format!("{}/{id}/approve", approvals::PREFIX);
        assert_eq!(
            send_request(&app, browser(Request::post(path), None)).await.0,
            StatusCode::OK
        );
        assert_eq!(
            send_request(&app, write(method, &act_secret, Some(id))).await.0,
            StatusCode::NO_CONTENT
        );
    }
}
