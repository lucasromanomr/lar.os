//! Only the real HTTPS tunnel dispatch can add public names to app listings.

use super::*;
use axum::{Router, middleware};
use lar_api::{apps, auth, mcp};
use lar_domain::auth::SessionReach;
use serde_json::{Value, json};

const LIST: &str = "/api/v1/apps";
const PUBLISHED: &str = "published.example.com";

struct NotesOnly;

#[async_trait]
impl AppAccessStore for NotesOnly {
    async fn granted(&self, _: i64) -> Result<GrantedApps, DomainError> {
        GrantedApps::parse(["notes"])
    }

    async fn replace(&self, _: i64, _: &GrantedApps) -> Result<(), DomainError> {
        unimplemented!()
    }
}

fn router(f: &Fixture, peer: [u8; 4]) -> Router {
    let (mut state, _) = crate::apps_read_state::state_with(false, f.apps.clone());
    state.access = GetAppAccess::new(Arc::new(NotesOnly));
    state.public_hosts = Some(f.public_hosts.clone());
    let protected = protect(
        Router::new()
            .nest(LIST, apps::routes(state))
            .route_layer(middleware::from_fn(auth::limit_members)),
        f.h.auth.clone(),
    );
    let mcp = protect(
        Router::new().nest(
            mcp::PATH,
            mcp::routes(mcp::McpState {
                api: protected.clone(),
            }),
        ),
        f.h.auth.clone(),
    );
    gateway::front(protected.merge(mcp), f.h.gateway.clone())
        .layer(MockConnectInfo(SocketAddr::from((peer, 50000))))
}

async fn get_apps(f: &Fixture, tunnel: bool, https: bool, host: &str, role: Role) -> Value {
    let addr = if tunnel { [127, 0, 0, 1] } else { [192, 168, 0, 10] };
    let reach = if tunnel {
        SessionReach::Internet
    } else {
        SessionReach::Home
    };
    let req = req("GET", host, LIST)
        .header("cf-connecting-ip", "203.0.113.15")
        .header("x-forwarded-proto", if https { "https" } else { "http" })
        .header(header::COOKIE, f.cookie_at(reach, role, Duration::from_secs(600)))
        .body(Body::empty())
        .unwrap();
    let res = router(f, addr).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
    serde_json::from_str(&text(res).await).unwrap()
}

fn public_host<'a>(body: &'a Value, id: &str) -> &'a Value {
    &body["apps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|app| app["id"] == id)
        .unwrap()["publicHost"]
}

async fn publish_notes(f: &Fixture) -> Route {
    let route =
        f.h.routes
            .insert(NewRoute {
                hostname: host(PUBLISHED),
                target: Upstream::parse("http://127.0.0.1:8096").unwrap(),
                gate: true,
                app_id: Some("notes".into()),
            })
            .await
            .unwrap();
    f.publications
        .0
        .lock()
        .unwrap()
        .push(fixture::publication(PUBLISHED, Some(route.id)));
    f.names.bump_revision();
    route
}

#[tokio::test]
async fn admin_receives_public_addresses_and_members_receive_only_their_visible_apps() {
    let f = Fixture::new().await;
    publish_notes(&f).await;
    let admin = get_apps(&f, true, true, LAR, Role::Admin).await;
    assert_eq!(admin["apps"].as_array().unwrap().len(), 2);
    assert_eq!(public_host(&admin, "notes"), PUBLISHED);
    assert_eq!(public_host(&admin, "music"), MUSIC);
    assert_eq!(admin["throughTunnel"], true);
    assert_eq!(
        admin["apps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|app| app["id"] == "notes")
            .unwrap()["publicAccess"],
        "publication"
    );
    assert_eq!(
        admin["apps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|app| app["id"] == "music")
            .unwrap()["publicAccess"],
        "automatic"
    );
    let member = get_apps(&f, true, true, LAR, Role::Member).await;
    assert_eq!(member["apps"].as_array().unwrap().len(), 1);
    assert_eq!(public_host(&member, "notes"), PUBLISHED);
    assert_eq!(member["otherContainers"], json!([]));
}

#[tokio::test]
async fn a_tunnel_listing_cannot_leak_to_lan_or_insecure_requests() {
    let f = Fixture::new().await;
    let over_tunnel = get_apps(&f, true, true, LAR, Role::Admin).await;
    assert_eq!(public_host(&over_tunnel, "notes"), APP);
    // Same Host and forged connector headers, but the client is not loopback.
    let lan = get_apps(&f, false, true, LAR, Role::Admin).await;
    assert_eq!(public_host(&lan, "notes"), &Value::Null);
    assert_eq!(public_host(&lan, "music"), &Value::Null);
    assert!(lan.get("throughTunnel").is_none());
    assert!(
        lan["apps"]
            .as_array()
            .unwrap()
            .iter()
            .all(|app| app.get("publicAccess").is_none())
    );
    let http = get_apps(&f, true, false, LAR, Role::Admin).await;
    assert_eq!(public_host(&http, "notes"), &Value::Null);
    let lan = router(&f, [192, 168, 0, 10])
        .oneshot(
            req("GET", "lan.example.com", LIST)
                .header(
                    header::COOKIE,
                    f.parent_cookie(Role::Admin, Duration::from_secs(600)),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        public_host(&serde_json::from_str(&text(lan).await).unwrap(), "notes"),
        &Value::Null
    );
}

#[tokio::test]
async fn explicit_publication_survives_disabling_automatic_addresses_until_its_route_is_disabled() {
    let f = Fixture::new().await;
    let route = publish_notes(&f).await;
    f.set_addresses_off(true);
    let off = get_apps(&f, true, true, LAR, Role::Admin).await;
    assert_eq!(public_host(&off, "notes"), PUBLISHED);
    assert_eq!(public_host(&off, "music"), &Value::Null);
    let unpublished = get_apps(&f, true, true, "unpublished.example.com", Role::Admin).await;
    assert_eq!(public_host(&unpublished, "notes"), &Value::Null);

    f.h.routes
        .update(
            route.id,
            RouteChange {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    f.names.bump_revision();
    let disabled = get_apps(&f, true, true, LAR, Role::Admin).await;
    assert_eq!(public_host(&disabled, "notes"), &Value::Null);
    f.set_addresses_off(false);
    let on_again = get_apps(&f, true, true, LAR, Role::Admin).await;
    assert_eq!(public_host(&on_again, "notes"), APP);
}

#[tokio::test]
async fn mcp_forwards_an_app_listing_without_the_tunnel_extension() {
    let f = Fixture::new().await;
    let body =
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_apps","arguments":{}}});
    let res = router(&f, [127, 0, 0, 1])
        .oneshot(
            visit("POST", LAR, mcp::PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .header(
                    header::COOKIE,
                    f.parent_cookie(Role::Admin, Duration::from_secs(600)),
                )
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = serde_json::from_str(&text(res).await).unwrap();
    let result = &body["result"];
    assert_ne!(result["isError"], true);
    let structured = &result["structuredContent"];
    assert_eq!(public_host(structured, "notes"), &Value::Null);
    assert_eq!(public_host(structured, "music"), &Value::Null);
}

#[tokio::test]
async fn the_automatic_host_can_only_be_framed_by_the_chosen_laros_name() {
    let fixture = Fixture::new().await;
    let other = "other.example.com";
    fixture
        .publications
        .0
        .lock()
        .unwrap()
        .push(fixture::publication(other, None));
    fixture.names.bump_revision();
    let overview = get_apps(&fixture, true, true, other, Role::Member).await;
    assert_eq!(overview["throughTunnel"], true);
    let visible = &overview["apps"][0];
    assert_eq!(visible["id"], "notes");
    assert_eq!(visible["publicHost"], APP);
    assert_eq!(visible["publicAccess"], "automaticTab");
}

#[tokio::test]
async fn member_open_url_uses_the_custom_name_only_for_visible_apps() {
    use lar_domain::apps::AppId;
    use lar_domain::cloudflare::{AppAddressChange, AppAddressNames};
    let f = Fixture::new().await;
    f.names
        .change(
            &AppId::parse("notes").unwrap(),
            &AppAddressChange::Label(Some("tv".into())),
            None,
            3000,
        )
        .await
        .unwrap();
    f.names
        .change(
            &AppId::parse("music").unwrap(),
            &AppAddressChange::Label(Some("radio".into())),
            None,
            3000,
        )
        .await
        .unwrap();
    let before = f.names.snapshot_count();
    let listed = get_apps(&f, true, true, LAR, Role::Member).await;
    assert_eq!(public_host(&listed, "notes"), "tv.example.com");
    assert_eq!(listed["apps"].as_array().unwrap().len(), 1);
    assert_eq!(f.names.snapshot_count(), before + 1);
    publish_notes(&f).await;
    let published = get_apps(&f, true, true, LAR, Role::Member).await;
    assert_eq!(public_host(&published, "notes"), PUBLISHED);
}

#[tokio::test]
async fn member_details_on_lan_show_only_the_requested_allowed_apps_address() {
    let f = Fixture::new().await;
    publish_notes(&f).await;
    let router = router(&f, [192, 168, 0, 10]);
    let send = |id| {
        let path = format!("{LIST}?id={id}&address=true");
        let request = req("GET", "lan.example.com", &path)
            .header(
                header::COOKIE,
                f.cookie_at(SessionReach::Home, Role::Member, Duration::from_secs(600)),
            )
            .body(Body::empty())
            .unwrap();
        router.clone().oneshot(request)
    };
    let allowed = send("notes").await.unwrap();
    assert_eq!(allowed.status(), StatusCode::OK);
    let data: Value = serde_json::from_str(&text(allowed).await).unwrap();
    assert_eq!(
        data["apps"][0]["displayAddress"],
        json!({"hostname":PUBLISHED,"published":true})
    );
    assert_eq!(public_host(&data, "notes"), &Value::Null);
    assert!(data.get("throughTunnel").is_none());
    assert_eq!(send("music").await.unwrap().status(), StatusCode::NOT_FOUND);
    let regular = get_apps(&f, false, false, "lan.example.com", Role::Member).await;
    assert!(regular["apps"][0].get("displayAddress").is_none());
}
