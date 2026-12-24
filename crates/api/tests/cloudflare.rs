#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::cloudflare::{self, AppAddressesState, CloudflareState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::cloudflare::{
    AppAddressTunnel, ConnectTunnel, CredentialService, DisableAppAddresses, EditAppAddress,
    EnableAppAddresses, GetAppAddressSetup, GetAppAddresses, GetTunnel, ListPublications,
    PreviewAppAddressLabel, PreviewAppAddresses, Publish, RemoveTunnel, ResolveTunnelHost, SetAutoNewApps,
    SetTunnel, TunnelLock, Unpublish,
};
use lar_application::gateway::ProxyTrust;
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::certificates::{ApiToken, NetworkIdentity};
use lar_domain::cloudflare::{
    AppAddressSettings, AppAddressStore, ConnectorState, DnsRecord, IngressRule, IngressSnapshot, NewIngress,
    NewPublication, Publication, PublicationStore, SavedCredential, TunnelApi, TunnelConnector, TunnelStore,
    TunnelToken, Zone,
};
use lar_domain::gateway::{Hostname, NewRoute, Route, RouteChange, RouteId, RouteRepository};
use serde_json::{Value, json};
use tower::ServiceExt;

#[path = "support/cloudflare_connect.rs"]
mod connect;
#[path = "support/cloudflare_oauth.rs"]
mod oauth;

#[path = "support/app_address_names.rs"]
#[allow(dead_code, reason = "Only the gateway tests drive cache timing and errors")]
mod address_names;

const ID: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";
const TOKEN: &str =
    "eyJhIjoiYWNjIiwidCI6IjZmZjQyYWUyLTc2NWQtNGFkZi04MTEyLTMxYzU1YzE1NTFlZiIsInMiOiJjMlZqIn0=";

struct World {
    app: axum::Router,
    connector: Arc<Connector>,
    trust: ProxyTrust,
    api: Arc<Api>,
    oauth: Arc<oauth::Provider>,
    credential: Arc<CredentialService>,
    apps: Arc<Apps>,
}

fn world() -> World {
    world_with_trial(false)
}

fn world_with_trial(trial: bool) -> World {
    world_with_options(trial, false, saved_key())
}

fn world_with_oauth(enabled: bool) -> World {
    world_with_options(false, enabled, saved_key())
}

fn saved_key() -> SavedCredential {
    SavedCredential::ApiKey(ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap())
}

fn world_with_options(trial: bool, enabled: bool, saved: SavedCredential) -> World {
    let store = Arc::new(Store::default());
    let connector = Arc::new(Connector::default());
    let trust = ProxyTrust::default();
    let lock = TunnelLock::default();
    let api = Arc::new(Api::default());
    let (tokens, provider, pending, clock) = oauth::credentials(enabled, saved);
    let publications = Arc::new(Publications::default());
    let routes = Arc::new(NoRoutes);
    let settings = Arc::new(AddressSettings::default());
    let apps = Arc::new(Apps::default());
    let remote = AppAddressTunnel::new(
        api.clone(),
        tokens.clone(),
        store.clone(),
        Arc::new(Network),
        ([0, 0, 0, 0], 3000).into(),
    );
    let set_tunnel = SetTunnel::new(store.clone(), connector.clone(), trust.clone(), lock.clone());
    let connect_tunnel = ConnectTunnel::new(
        tokens.clone(),
        store.clone(),
        api.clone(),
        Arc::new(connect::Addresses),
        set_tunnel.clone(),
        3000,
    );
    let names = Arc::new(address_names::Names::new(
        settings.clone(),
        publications.clone(),
        routes.clone(),
        apps.clone(),
    ));
    let resolver = ResolveTunnelHost::new(names.clone(), 3000);
    let edit = EditAppAddress::new(remote.clone(), names);
    let resources = lar_application::cloudflare::PublicationResources::new(api.clone(), publications.clone());
    let state = CloudflareState {
        app_addresses: AppAddressesState {
            setup: GetAppAddressSetup::new(remote.clone(), publications.clone()),
            preview: PreviewAppAddresses::new(resolver.clone(), 3000),
            read: GetAppAddresses::new(remote.clone(), resolver),
            preview_label: PreviewAppAddressLabel::new(edit.clone()),
            edit,
            enable: EnableAppAddresses::new(
                remote,
                connector.clone(),
                publications.clone(),
                settings.clone(),
                routes.clone(),
                lock.clone(),
            ),
            set_auto_new_apps: SetAutoNewApps::new(settings.clone(), lock.clone()),
            disable: DisableAppAddresses::new(
                api.clone(),
                tokens.clone(),
                store.clone(),
                settings.clone(),
                lock.clone(),
            ),
            trial,
        },
        get_tunnel: GetTunnel::new(store.clone(), connector.clone(), tokens.clone(), api.clone()),
        oauth: oauth::state(
            tokens.as_ref().clone(),
            provider.clone(),
            pending,
            clock,
            connect_tunnel.clone(),
        ),
        connect_tunnel,
        set_tunnel,
        remove_tunnel: RemoveTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            lock.clone(),
            tokens.clone(),
            api.clone(),
            settings.clone(),
            resources.clone(),
        ),
        list_publications: ListPublications::new(publications.clone()),
        publish: Publish::new(
            api.clone(),
            tokens.clone(),
            store.clone(),
            publications.clone(),
            routes.clone(),
            "http://127.0.0.1:3000".into(),
            lock.clone(),
        ),
        unpublish: Unpublish::new(
            resources,
            tokens.clone(),
            store,
            routes,
            settings,
            "http://127.0.0.1:3000".into(),
            lock,
        ),
    };
    let app = axum::Router::new().nest("/api/v1/cloudflare", cloudflare::routes(state));
    World {
        app,
        connector,
        trust,
        api,
        oauth: provider,
        credential: tokens,
        apps,
    }
}

async fn send(app: &axum::Router, method: &str, body: Option<Value>) -> (StatusCode, String) {
    call(app, method, "/api/v1/cloudflare/tunnel", body).await
}

async fn call(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, String) {
    let req = Request::builder().method(method).uri(uri);
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn tunnel_lifecycle_never_returns_the_token() {
    let World {
        app,
        connector,
        trust,
        ..
    } = world();
    let (_, body) = send(&app, "GET", None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({
            "configured": false, "tunnelId": null, "tunnelName": null, "accountName": null, "connector": "absent",
            "apiTokenConfigured": true, "credential": "apiKey", "reconnectNeeded": false, "oauthAvailable": false, "connections": null, "createdByLaros": false
        })
    );

    let (status, body) = send(&app, "PUT", Some(json!({ "token": "nonsense-secret-ish" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!body.contains("nonsense"), "input is not echoed: {body}");

    let pasted = format!("sudo cloudflared service install {TOKEN}");
    let (status, body) = send(&app, "PUT", Some(json!({ "token": pasted }))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({
            "configured": true, "tunnelId": ID, "tunnelName": "LarOS Home", "accountName": null, "connector": "running",
            "apiTokenConfigured": true, "credential": "apiKey", "reconnectNeeded": false, "oauthAvailable": false, "connections": 4, "createdByLaros": false
        })
    );
    assert_eq!(connector.0.lock().unwrap().as_deref(), Some(TOKEN));
    assert!(trust.cloudflare());

    let (status, _) = send(&app, "DELETE", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(connector.0.lock().unwrap().is_none());
    assert!(!trust.cloudflare());
}

#[tokio::test]
async fn publish_and_unpublish_a_host_name() {
    let w = world();
    let path = "/api/v1/cloudflare/publications";
    let body = Some(json!({ "hostname": "lar.example.com" }));
    let (status, _) = call(&w.app, "POST", path, body.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "no tunnel yet");

    send(&w.app, "PUT", Some(json!({ "token": TOKEN }))).await;
    let (status, created) = call(&w.app, "POST", path, body).await;
    assert_eq!(status, StatusCode::CREATED);
    let expected = json!({
        "id": 1, "hostname": "lar.example.com", "url": "https://lar.example.com",
        "routeId": null, "createdRoute": false, "createdDnsRecord": true
    });
    assert_eq!(serde_json::from_str::<Value>(&created).unwrap(), expected);
    let (_, listed) = call(&w.app, "GET", path, None).await;
    assert_eq!(serde_json::from_str::<Value>(&listed).unwrap(), json!([expected]));

    let (status, _) = call(&w.app, "POST", path, Some(json!({ "hostname": "not a host" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = call(&w.app, "DELETE", &format!("{path}/1"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&w.app, "DELETE", &format!("{path}/1"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        *w.api.0.lock().unwrap(),
        [
            format!("cname+ lar.example.com {ID}.cfargotunnel.com"),
            "ingress+ lar.example.com http://127.0.0.1:3000".to_owned(),
            "ingress- lar.example.com".to_owned(),
            "cname- r1".to_owned(),
        ]
    );
}

#[path = "support/api_token_state.rs"]
mod api_token_state;
#[path = "cloudflare/app_addresses.rs"]
mod app_addresses;
#[path = "support/approval_state.rs"]
mod approval_state;

#[path = "cloudflare/provider_fixture.rs"]
mod provider_fixture;
#[path = "cloudflare/session.rs"]
mod session;
#[path = "cloudflare/store_fixtures.rs"]
mod store_fixtures;

use provider_fixture::Api;
use session::NoOne;
use store_fixtures::*;
