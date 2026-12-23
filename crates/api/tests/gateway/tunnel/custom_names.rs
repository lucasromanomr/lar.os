//! Proves that a custom host receives the same gate, proxy and origin protections.

use super::*;
use lar_domain::apps::AppId;
use lar_domain::cloudflare::{AppAddressChange, AppAddressNames};

const TV: &str = "tv.example.com";

async fn edit(f: &Fixture, app: &str, change: AppAddressChange) {
    f.names
        .change(&AppId::parse(app).unwrap(), &change, None, 3000)
        .await
        .unwrap();
}

async fn name(f: &Fixture, app: &str, label: &str) {
    edit(f, app, AppAddressChange::Label(Some(label.into()))).await;
}

#[tokio::test]
async fn custom_name_uses_laros_sign_in_permissions_framing_and_cookies() {
    let f = Fixture::new().await;
    name(&f, "notes", "tv").await;
    let opening = start(&f, TV, "/", None).await;
    let member = f.parent_cookie(Role::Member, Duration::from_secs(600));
    let forbidden = f
        .request(visit("GET", LAR, &opening.entry).header(header::COOKIE, member))
        .await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    let admin = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie = app_cookie(&f, TV, &admin).await;
    let custom = f
        .request(visit("GET", TV, "/").header(header::COOKIE, format!("{cookie}; theme=dark")))
        .await;
    let automatic_cookie = app_cookie(&f, MUSIC, &admin).await;
    let automatic = f
        .request(visit("GET", MUSIC, "/").header(header::COOKIE, format!("{automatic_cookie}; theme=dark")))
        .await;
    assert_eq!(custom.status(), StatusCode::OK);
    for header in [
        header::CONTENT_SECURITY_POLICY,
        header::X_FRAME_OPTIONS,
        header::CACHE_CONTROL,
    ] {
        assert_eq!(
            custom.headers().get_all(&header).iter().collect::<Vec<_>>(),
            automatic.headers().get_all(&header).iter().collect::<Vec<_>>()
        );
    }
    assert_eq!(cookies(&custom), ["app=value"]);
    assert_eq!(cookies(&custom), cookies(&automatic));
    assert_eq!(text(custom).await, "theme=dark");
    let redirect = f
        .request(visit("GET", TV, "/hop").header(header::COOKIE, &cookie))
        .await;
    assert_eq!(location(&redirect), "/inside?x=1");
    f.parent_cookie(Role::Member, Duration::from_secs(600));
    let denied = f
        .request(visit("GET", TV, "/").header(header::COOKIE, cookie))
        .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn custom_names_block_sibling_writes_and_upgrades_but_allow_independent_sign_in() {
    let f = Fixture::new().await;
    f.install("photos", 8088).await;
    name(&f, "notes", "tv").await;
    name(&f, "photos", "photos").await;
    let admin = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let tv = app_cookie(&f, TV, &admin).await;
    let music = app_cookie(&f, MUSIC, &admin).await;
    for (origin, destination, cookie) in [
        (MUSIC, TV, &tv),
        (TV, MUSIC, &music),
        ("photos.example.com", TV, &tv),
        (LAR, TV, &tv),
    ] {
        let make = |method| {
            visit(method, destination, "/ws")
                .header(header::ORIGIN, format!("https://{origin}"))
                .header(header::COOKIE, cookie)
        };
        for request in [
            make("POST"),
            make("GET")
                .header(header::CONNECTION, "upgrade")
                .header(header::UPGRADE, "websocket"),
        ] {
            let response = f.request(request).await;
            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{origin} -> {destination}"
            );
            assert_private(&response);
        }
    }
    let external = f
        .request(
            visit("POST", TV, "/")
                .header(header::ORIGIN, "https://auth.example.com")
                .header("sec-fetch-site", "same-site")
                .header(header::COOKIE, tv),
        )
        .await;
    assert_eq!(external.status(), StatusCode::OK);
}

#[tokio::test]
async fn unknown_off_and_previous_names_share_one_404_on_every_entry_path() {
    let f = Fixture::new().await;
    name(&f, "notes", "tv").await;
    let opening = start(&f, TV, "/", None).await;
    name(&f, "notes", "player").await;
    name(&f, "music", "radio").await;
    edit(&f, "music", AppAddressChange::Enabled(false)).await;
    for scheme in ["http", "https"] {
        for path in ["/", "/.lar/login", "/.lar/logout", "/.lar/enter", ENTRY] {
            let mut expected = None;
            for host in ["unknown.example.com", "radio.example.com", TV] {
                let response = f
                    .request(
                        req("GET", host, path)
                            .header("cf-connecting-ip", "203.0.113.15")
                            .header("x-forwarded-proto", scheme),
                    )
                    .await;
                assert_identical_404(response, &mut expected).await;
            }
        }
        let mut expected = None;
        for host in ["unknown.example.com", "radio.example.com", TV] {
            let path = opening.entry.replace(TV, host);
            let response = f
                .request(
                    req("GET", LAR, &path)
                        .header("cf-connecting-ip", "203.0.113.15")
                        .header("x-forwarded-proto", scheme),
                )
                .await;
            assert_identical_404(response, &mut expected).await;
        }
    }
}

async fn assert_identical_404(
    response: axum::response::Response,
    expected: &mut Option<(HeaderMap, String)>,
) {
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let headers = response.headers().clone();
    let signature = (headers, text(response).await);
    if let Some(expected) = expected {
        assert_eq!(&signature, expected);
    } else {
        *expected = Some(signature);
    }
}

#[tokio::test]
async fn a_previous_ticket_cannot_open_the_new_name_or_a_new_owner_at_the_old_name() {
    let f = Fixture::new().await;
    name(&f, "notes", "tv").await;
    let admin = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let opening = start(&f, TV, "/", None).await;
    let wrong_host = issue(&f, TV, &opening, &admin).await;
    let wrong_app = issue(&f, TV, &opening, &admin).await;
    let old_cookie = app_cookie(&f, TV, &admin).await;
    name(&f, "notes", "player").await;
    name(&f, "music", "tv").await;
    for (host, ticket) in [("player.example.com", &wrong_host), (TV, &wrong_app)] {
        let refused = accept(&f, host, ticket, &opening.state).await;
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
        assert!(cookies(&refused).is_empty());
    }
    let stale_gate = f
        .request(visit("GET", TV, "/").header(header::COOKIE, old_cookie))
        .await;
    assert_eq!(stale_gate.status(), StatusCode::FOUND);
    let fresh_gate = app_cookie(&f, TV, &admin).await;
    assert_eq!(
        f.request(visit("GET", TV, "/").header(header::COOKIE, fresh_gate))
            .await
            .status(),
        StatusCode::OK
    );
}
