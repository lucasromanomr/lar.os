//! Origin boundaries for writes to apps behind a gate session.

use super::*;

#[tokio::test]
async fn automatic_addresses_block_sibling_writes_with_a_gate_cookie() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie = app_cookie(&f, APP, &parent).await;

    for (method, origins, site) in [
        ("POST", &["https://music-lar.example.com"][..], None),
        ("PUT", &["https://LAR.EXAMPLE.COM.:8443"][..], None),
        ("DELETE", &["null"][..], Some("same-site")),
        ("POST", &[][..], Some("same-site")),
        (
            "POST",
            &["https://notes-lar.example.com", "https://music-lar.example.com"][..],
            None,
        ),
        (
            "POST",
            &["https://notes-lar.example.com, https://music-lar.example.com"][..],
            None,
        ),
        ("POST", &["https://music-lar.example.com/path"][..], None),
        ("POST", &["https://music-lar.example.com:invalid"][..], None),
        ("POST", &["https://person@music-lar.example.com"][..], None),
    ] {
        let res = f.request(write(method, &cookie, origins, site)).await;
        assert_eq!(
            res.status(),
            StatusCode::FORBIDDEN,
            "{method} {origins:?} {site:?}"
        );
        assert_private(&res);
        assert!(!res.headers().contains_key(header::SET_COOKIE));
    }
}

#[tokio::test]
async fn automatic_addresses_keep_reads_same_host_and_other_clients_working() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie = app_cookie(&f, APP, &parent).await;

    for (method, origins, site) in [
        ("GET", &["https://music-lar.example.com"][..], Some("same-site")),
        ("HEAD", &[][..], Some("same-site")),
        ("OPTIONS", &["https://lar.example.com"][..], Some("same-site")),
        (
            "POST",
            &["https://NOTES-LAR.EXAMPLE.COM.:8443"][..],
            Some("same-site"),
        ),
        ("POST", &["https://news.example.com"][..], Some("same-site")),
        (
            "POST",
            &["https://uninstalled-lar.example.com"][..],
            Some("same-site"),
        ),
        (
            "POST",
            &["https://music-lar.other.example.com"][..],
            Some("same-site"),
        ),
        ("POST", &["http://[::1]:8080"][..], Some("cross-site")),
        ("POST", &["null"][..], None),
        ("POST", &["null"][..], Some("cross-site")),
        ("POST", &[][..], None),
    ] {
        let res = f.request(write(method, &cookie, origins, site)).await;
        assert_eq!(res.status(), StatusCode::OK, "{method} {origins:?} {site:?}");
        if method != "HEAD" {
            assert_eq!(text(res).await, "theme=dark");
        }
    }
}

#[tokio::test]
async fn automatic_origin_checks_leave_gateway_entry_and_login_responses_alone() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let opening = start(&f, APP, "/web", None).await;
    let enter = issue(&f, APP, &opening, &parent).await;
    let entered = f
        .request(
            visit("GET", APP, &enter)
                .header(header::COOKIE, &opening.state)
                .header("sec-fetch-site", "same-site"),
        )
        .await;
    assert_eq!(entered.status(), StatusCode::FOUND);
    assert_eq!(location(&entered), "/web");

    let challenge = f
        .request(visit("POST", APP, "/write").header(header::ORIGIN, "https://music-lar.example.com"))
        .await;
    assert_eq!(challenge.status(), StatusCode::UNAUTHORIZED);
    assert_private(&challenge);

    let login = f.request(visit("POST", APP, "/.lar/login")).await;
    let same_site_login = f
        .request(visit("POST", APP, "/.lar/login").header("sec-fetch-site", "same-site"))
        .await;
    assert_eq!(same_site_login.status(), login.status());
}

#[tokio::test]
async fn explicit_publications_keep_accepting_sibling_origins() {
    let f = Fixture::new().await;
    let published = "tv.example.com";
    f.h.route(published, fixture::spawn_echo().await, true).await;
    let route = f.h.routes.list().await.unwrap().remove(0);
    f.publications
        .0
        .lock()
        .unwrap()
        .push(fixture::publication(published, Some(route.id)));
    f.names.bump_revision();
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie = app_cookie(&f, published, &parent).await;
    let res = f
        .request(
            visit("POST", published, "/write")
                .header(header::COOKIE, cookie)
                .header(header::ORIGIN, "https://music-lar.example.com")
                .header("sec-fetch-site", "same-site"),
        )
        .await;
    assert_eq!(res.status(), StatusCode::OK);
}

fn write(method: &str, cookie: &str, origins: &[&str], site: Option<&str>) -> axum::http::request::Builder {
    let mut request = visit(method, APP, "/write").header(header::COOKIE, format!("{cookie}; theme=dark"));
    for origin in origins {
        request = request.header(header::ORIGIN, *origin);
    }
    if let Some(site) = site {
        request = request.header("sec-fetch-site", site);
    }
    request
}
