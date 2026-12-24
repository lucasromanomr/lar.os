//! Tunnel trust, host resolution and the response headers of proxied apps.

use super::*;
use axum::http::Version;
use lar_domain::apps::AppId;

#[tokio::test]
async fn wildcard_hosts_fail_closed_with_a_narrow_acme_exception() {
    let f = Fixture::new().await;
    for (name, path) in [
        ("missing.example.com", "/"),
        ("invalid_name.example.com", "/"),
        ("", "/"),
        ("missing.example.com", "/.well-known/acme-challenge/"),
        (
            "missing.example.com",
            "/.well-known/acme-challenge/pending-proof/other",
        ),
    ] {
        let res = f.request(visit("GET", name, path)).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{name} {path}");
        assert!(!text(res).await.contains("lar web"));
    }
    let challenge = f
        .request(visit(
            "GET",
            "missing.example.com",
            "/.well-known/acme-challenge/pending-proof",
        ))
        .await;
    assert_eq!(text(challenge).await, "acme proof");
    let missing = f
        .request(visit(
            "GET",
            "missing.example.com",
            "/.well-known/acme-challenge/unknown",
        ))
        .await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let elsewhere = f.request(visit("GET", "outside.test", "/")).await;
    assert_eq!(text(elsewhere).await, "lar web at outside.test");
    let chosen = f.request(visit("GET", LAR, "/")).await;
    assert_eq!(text(chosen).await, "lar web at lar.example.com");

    f.settings.fail.store(true, Ordering::Relaxed);
    f.names.bump_revision();
    let failed = f.request(visit("GET", APP, "/")).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!text(failed).await.contains("lar web"));
}

#[tokio::test]
async fn lan_headers_and_feature_off_keep_the_existing_dispatch() {
    let f = Fixture::new().await;
    let lan = f
        .router(false)
        .oneshot(visit("GET", APP, "/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(text(lan).await, "lar web");
    let lan_entry = f
        .router(false)
        .oneshot(visit("GET", LAR, ENTRY).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(lan_entry.status(), StatusCode::NOT_FOUND);
    f.set_addresses_off(true);
    assert_eq!(
        text(f.request(visit("GET", APP, "/")).await).await,
        "lar web at notes-lar.example.com"
    );
}

#[tokio::test]
async fn app_install_and_removal_are_visible_and_disabled_routes_reserve_the_name() {
    let f = Fixture::new().await;
    let id = AppId::parse("notes").unwrap();
    f.uninstall(&id).await;
    assert_eq!(
        f.request(visit("GET", APP, "/")).await.status(),
        StatusCode::NOT_FOUND
    );
    let upstream = fixture::spawn_echo().await;
    f.install(id.as_str(), upstream.port()).await;
    assert_eq!(
        f.request(visit("GET", APP, "/")).await.status(),
        StatusCode::FOUND
    );
    f.h.route(APP, upstream, false).await;
    f.names.bump_revision();
    let explicit = f.request(visit("GET", APP, "/")).await;
    assert_eq!(explicit.status(), StatusCode::OK);
    assert_eq!(explicit.headers()[header::X_FRAME_OPTIONS], "DENY");
    let route = f.h.routes.list().await.unwrap().remove(0);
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
    assert_eq!(
        f.request(visit("GET", APP, "/")).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn insecure_or_ambiguous_scheme_redirects_reads_and_refuses_writes_without_cookies() {
    let f = Fixture::new().await;
    for (method, status) in [
        ("GET", StatusCode::FOUND),
        ("HEAD", StatusCode::FOUND),
        ("POST", StatusCode::FORBIDDEN),
    ] {
        let res = f
            .request(
                req(method, APP, "/inside?x=1")
                    .header("cf-connecting-ip", "203.0.113.15")
                    .header("x-forwarded-proto", "http")
                    .header("x-forwarded-proto", "https"),
            )
            .await;
        assert_eq!(res.status(), status);
        assert!(cookies(&res).is_empty());
        assert_private(&res);
        if status == StatusCode::FOUND {
            assert_eq!(location(&res), "https://notes-lar.example.com/inside?x=1");
        }
    }
    let res = f
        .request(visit("GET", APP, "/").header("cf-visitor", r#"{"scheme":"http"}"#))
        .await;
    assert_eq!(location(&res), "https://notes-lar.example.com/");
    assert!(cookies(&res).is_empty());
}

#[tokio::test]
async fn absolute_uris_and_http2_authority_must_agree_with_host() {
    let f = Fixture::new().await;
    for version in [Version::HTTP_11, Version::HTTP_2] {
        let uri = format!("https://{MUSIC}/");
        let res = f.request(visit("GET", APP, &uri).version(version)).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        assert!(cookies(&res).is_empty());
        let uri = format!("https://{APP}/");
        let allowed = f.request(visit("GET", APP, &uri).version(version)).await;
        assert_eq!(allowed.status(), StatusCode::FOUND);
        assert!(location(&allowed).contains("host=notes-lar.example.com"));
    }
    let duplicate = f
        .request(visit("GET", APP, "/").header(header::HOST, MUSIC))
        .await;
    assert_eq!(duplicate.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_app_only_receives_its_own_cookies_and_only_chosen_laros_can_frame_it() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie = app_cookie(&f, APP, &parent).await;
    let res = f
        .request(visit("GET", APP, "/web").header(
            header::COOKIE,
            format!(
                "{cookie}; {parent}; LAR_GATE_STATE=filtered; __Host-lar_gate_state=filtered; theme=dark"
            ),
        ))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(cookies(&res), ["app=value"]);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, max-age=600");
    assert!(res.headers().get(header::X_FRAME_OPTIONS).is_none());
    let policies: Vec<_> = res
        .headers()
        .get_all(header::CONTENT_SECURITY_POLICY)
        .iter()
        .collect();
    assert_eq!(
        policies,
        ["default-src 'self'", "frame-ancestors https://lar.example.com"]
    );
    assert_eq!(text(res).await, "theme=dark");
    let hop = f
        .request(visit("GET", APP, "/hop").header(header::COOKIE, cookie))
        .await;
    assert_eq!(location(&hop), "/inside?x=1");
    let own_page = f.request(visit("GET", APP, "/.lar/logout")).await;
    assert_eq!(own_page.headers()[header::X_FRAME_OPTIONS], "DENY");
    assert_private(&own_page);
}

#[tokio::test]
async fn websocket_requires_a_gate_cookie_and_strips_credentials_before_upgrade() {
    use tokio_tungstenite::tungstenite::{Error, Message, client::IntoClientRequest};
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie = app_cookie(&f, APP, &parent).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = f.front();
    let server = tokio::spawn(async move {
        axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
            .await
            .unwrap();
    });
    let request = |cookies: &str| {
        let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
        let headers = req.headers_mut();
        for (key, value) in [
            ("host", APP),
            ("cf-connecting-ip", "203.0.113.15"),
            ("x-forwarded-proto", "https"),
            ("accept", "text/html"),
            ("cookie", cookies),
        ] {
            headers.insert(key, value.parse().unwrap());
        }
        req
    };
    let unauth = tokio_tungstenite::connect_async(request("theme=dark"))
        .await
        .unwrap_err();
    assert!(matches!(unauth, Error::Http(res) if res.status() == StatusCode::UNAUTHORIZED));
    let all = format!("{cookie}; {parent}; LAR_GATE_STATE=filtered; theme=dark");
    for origin in [Some("https://music-lar.example.com"), Some("null"), None] {
        let mut blocked = request(&all);
        blocked
            .headers_mut()
            .insert("sec-fetch-site", "same-site".parse().unwrap());
        if let Some(origin) = origin {
            blocked
                .headers_mut()
                .insert(header::ORIGIN, origin.parse().unwrap());
        }
        let error = tokio_tungstenite::connect_async(blocked).await.unwrap_err();
        assert!(matches!(error, Error::Http(res) if res.status() == StatusCode::FORBIDDEN));
    }
    let mut allowed = request(&all);
    allowed
        .headers_mut()
        .insert(header::ORIGIN, "https://notes-lar.example.com".parse().unwrap());
    let (mut socket, _) = tokio_tungstenite::connect_async(allowed).await.unwrap();
    socket.send(Message::Text("hello".into())).await.unwrap();
    let echo = tokio::time::timeout(Duration::from_secs(5), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(echo.into_text().unwrap().as_str(), "echo hello; theme=dark");
    server.abort();
}

#[tokio::test]
async fn laros_moves_to_https_on_the_public_name_only() {
    let f = Fixture::new().await;
    let secure = f.request(visit("GET", LAR, "/")).await;
    assert_eq!(
        secure.headers()[header::STRICT_TRANSPORT_SECURITY],
        "max-age=2592000"
    );
    let plain = f
        .request(req("GET", LAR, "/apps?x=1").header("cf-connecting-ip", "203.0.113.15"))
        .await;
    assert_eq!(location(&plain), "https://lar.example.com/apps?x=1");
    let home = req("GET", LAR, "/").body(Body::empty()).unwrap();
    let home = f.router(false).oneshot(home).await.unwrap();
    assert_eq!(home.status(), StatusCode::OK);
    assert!(!home.headers().contains_key(header::STRICT_TRANSPORT_SECURITY));
}
