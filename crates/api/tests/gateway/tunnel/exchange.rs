//! Ticket exchange and parent-session boundaries through real HTTP handlers.

use super::*;

#[tokio::test]
async fn replay_and_wrong_host_consume_the_ticket_and_end_at_a_retry_link() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let opening = start(&f, APP, "/watch?q=1", None).await;
    for wrong in [MUSIC, "missing.example.com", "elsewhere.test"] {
        let enter = issue(&f, APP, &opening, &parent).await;
        let res = accept(&f, wrong, &enter, &opening.state).await;
        assert_ne!(res.status(), StatusCode::FOUND);
        let retry = accept(&f, APP, &enter, &opening.state).await;
        assert_eq!(retry.status(), StatusCode::UNAUTHORIZED);
        assert!(retry.headers().get(header::LOCATION).is_none());
        assert_private(&retry);
        let page = text(retry).await;
        assert!(page.contains("<a href=\"/watch?q=1\">") && !page.contains("password"));
    }
    let enter = issue(&f, APP, &opening, &parent).await;
    let entered = accept(&f, APP, &enter, &opening.state).await;
    assert_eq!(location(&entered), "/watch?q=1");
    assert_private(&entered);
    assert!(
        cookies(&entered)
            .iter()
            .any(|v| v.starts_with("lar_gate_state=;") && v.contains("Max-Age=0"))
    );
    let replay = accept(&f, APP, &enter, &opening.state).await;
    assert_eq!(replay.status(), StatusCode::UNAUTHORIZED);
    assert!(replay.headers().get(header::LOCATION).is_none());
}

#[tokio::test]
async fn bad_missing_or_expired_state_cannot_be_used_and_there_is_no_challenge_loop() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let opening = start(&f, APP, "/watch", None).await;
    let other = start(&f, APP, "/", None).await;
    let scoped_only = opening.state.split(';').next().unwrap();
    for cookie in ["", scoped_only, other.state.as_str()] {
        let enter = issue(&f, APP, &opening, &parent).await;
        let failed = accept(&f, APP, &enter, cookie).await;
        assert_eq!(failed.status(), StatusCode::UNAUTHORIZED);
        assert!(cookies(&failed).is_empty());
        assert!(failed.headers().get(header::LOCATION).is_none());
        assert!(text(failed).await.contains("<a href=\"/watch\">"));
        assert_eq!(
            accept(&f, APP, &enter, &opening.state).await.status(),
            StatusCode::UNAUTHORIZED
        );
    }
    let enter = issue(&f, APP, &opening, &parent).await;
    f.clock.0.store(30, Ordering::Relaxed);
    assert_eq!(
        accept(&f, APP, &enter, &opening.state).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn app_entry_rejects_bad_queries_and_redirects_only_to_resolved_gated_hosts() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let opening = start(&f, APP, "/", None).await;
    for query in [
        opening.entry.replace(APP, "outside.test"),
        opening.entry.replace(APP, "missing.example.com"),
        opening.entry.replace("state=", "state=%ZZ"),
        opening.entry.replace("next=", "next=%E0%A4"),
        format!("{}&host=notes-lar.example.com", opening.entry),
        format!("{}&state={}", opening.entry, "a".repeat(43)),
    ] {
        let res = f
            .request(visit("GET", LAR, &query).header(header::COOKIE, &parent))
            .await;
        assert!(res.status().is_client_error());
        assert!(res.headers().get(header::LOCATION).is_none());
        assert_private(&res);
    }

    for unsafe_next in ["%2F%2Foutside.test", "/x/%2e%2e/.lar/enter"] {
        let query = opening.entry.replace("next=/", &format!("next={unsafe_next}"));
        let returned = f
            .request(visit("GET", LAR, &query).header(header::COOKIE, &parent))
            .await;
        let enter = after_host(location(&returned), APP);
        let accepted = accept(&f, APP, enter, &opening.state).await;
        assert_eq!(location(&accepted), "/");
    }

    let valid = issue(&f, APP, &opening, &parent).await;
    let repeated = format!("{valid}&next=/repeated");
    assert_eq!(
        accept(&f, APP, &repeated, &opening.state).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        accept(&f, APP, &valid, &opening.state).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn entry_uses_only_the_cookie_and_checks_member_access() {
    let f = Fixture::new().await;
    let opening = start(&f, APP, "/", None).await;
    let bearer_only = f
        .request(visit("GET", LAR, &opening.entry).header(header::AUTHORIZATION, "Bearer lar_test_token"))
        .await;
    assert_eq!(
        location(&bearer_only),
        opening.entry.replace(ENTRY, "/open-app"),
        "the sign-in page keeps the whole request"
    );
    assert_private(&bearer_only);
    let member = f.parent_cookie(Role::Member, Duration::from_secs(600));
    let denied = f
        .request(visit("GET", LAR, &opening.entry).header(header::COOKIE, member))
        .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert!(denied.headers().get(header::LOCATION).is_none());

    let admin = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie_and_header = f
        .request(
            visit("GET", LAR, &opening.entry)
                .header(header::COOKIE, admin)
                .header(header::AUTHORIZATION, "Bearer lar_ignored"),
        )
        .await;
    assert!(location(&cookie_and_header).starts_with("https://notes-lar.example.com/.lar/enter?"));
    let alternate = f.request(visit("GET", "outside.test", &opening.entry)).await;
    assert_eq!(alternate.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn gate_token_is_host_bound_and_parent_logout_closes_the_app() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let app = app_cookie(&f, APP, &parent).await;
    let valid = f
        .request(visit("GET", APP, "/").header(header::COOKIE, &app))
        .await;
    assert_eq!(valid.status(), StatusCode::OK);
    let wrong_host = f
        .request(visit("GET", MUSIC, "/").header(header::COOKIE, &app))
        .await;
    assert_eq!(wrong_host.status(), StatusCode::FOUND);
    let false_parent = f
        .request(
            visit("GET", LAR, "/api/test/session")
                .header(header::COOKIE, app.replacen("lar_gate", "lar_session", 1)),
        )
        .await;
    assert_eq!(false_parent.status(), StatusCode::UNAUTHORIZED);

    let logged_out = f
        .request(visit("POST", LAR, "/api/v1/auth/logout").header(header::COOKIE, parent))
        .await;
    assert!(logged_out.status().is_success());
    let closed = f
        .request(visit("GET", APP, "/").header(header::COOKIE, app))
        .await;
    assert_eq!(closed.status(), StatusCode::FOUND);
}

#[tokio::test]
async fn gate_logout_leaves_the_parent_session_and_expiry_closes_other_apps() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(40));
    let app = app_cookie(&f, APP, &parent).await;
    let music = app_cookie(&f, MUSIC, &parent).await;
    let res = f
        .request(visit("POST", APP, "/.lar/logout").header(header::COOKIE, &app))
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_private(&res);
    assert!(cookies(&res)[0].starts_with("lar_gate=;"));
    assert_eq!(
        f.request(visit("GET", APP, "/").header(header::COOKIE, app))
            .await
            .status(),
        StatusCode::FOUND
    );
    assert_eq!(
        f.request(visit("GET", LAR, "/api/test/session").header(header::COOKIE, &parent))
            .await
            .status(),
        StatusCode::OK
    );
    f.clock.0.store(40, Ordering::Relaxed);
    assert_eq!(
        f.request(visit("GET", MUSIC, "/").header(header::COOKIE, music))
            .await
            .status(),
        StatusCode::FOUND
    );
}

#[tokio::test]
async fn concurrent_entries_reuse_browser_state_on_one_host_and_keep_other_hosts_isolated() {
    let f = Fixture::new().await;
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let a = start(&f, APP, "/a", None).await;
    let b = start(&f, APP, "/b", Some(&a.state)).await;
    let c = start(&f, MUSIC, "/c", None).await;
    assert_eq!(a.state, b.state);
    assert_ne!(a.state, c.state);
    let (a_path, b_path, c_path) = tokio::join!(
        issue(&f, APP, &a, &parent),
        issue(&f, APP, &b, &parent),
        issue(&f, MUSIC, &c, &parent)
    );
    let first = accept(&f, APP, &a_path, &a.state).await;
    assert_eq!(location(&first), "/a");
    assert!(!cookies(&first).iter().any(|v| v.contains("Max-Age=0")));
    let (second, other) = tokio::join!(
        accept(&f, APP, &b_path, &b.state),
        accept(&f, MUSIC, &c_path, &c.state)
    );
    assert_eq!(location(&second), "/b");
    assert_eq!(location(&other), "/c");
    assert!(cookies(&second).iter().any(|v| v.starts_with("lar_gate_state=;")));
}

#[tokio::test]
async fn explicit_routes_only_join_sso_when_gated_and_published_in_the_same_zone() {
    let f = Fixture::new().await;
    let published = "tv.example.com";
    let upstream = fixture::spawn_echo().await;
    f.h.route(published, upstream, true).await;
    let old_gate = f.request(visit("GET", published, "/")).await;
    assert!(location(&old_gate).starts_with("/.lar/login?"));
    let route = f.h.routes.list().await.unwrap().remove(0);
    f.publications
        .0
        .lock()
        .unwrap()
        .push(fixture::publication(published, Some(route.id)));
    f.names.bump_revision();
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let cookie = app_cookie(&f, published, &parent).await;
    let proxied = f
        .request(visit("GET", published, "/").header(header::COOKIE, cookie))
        .await;
    assert_eq!(proxied.status(), StatusCode::OK);
    assert_eq!(proxied.headers()[header::X_FRAME_OPTIONS], "DENY");
}

#[tokio::test]
async fn an_app_address_never_asks_for_the_password() {
    let f = Fixture::new().await;
    let old_page = f.request(visit("GET", APP, "/.lar/login?next=/watch")).await;
    assert_eq!(old_page.status(), StatusCode::FOUND);
    assert_eq!(location(&old_page), "/watch");
    let form = Request::builder()
        .method("POST")
        .uri("/.lar/login")
        .header(header::HOST, APP)
        .header("cf-connecting-ip", "203.0.113.15")
        .header("x-forwarded-proto", "https")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("username=lucas&password=secret-pass"))
        .unwrap();
    let posted = f.router(true).oneshot(form).await.unwrap();
    assert_eq!(posted.status(), StatusCode::NOT_FOUND);
    assert!(cookies(&posted).is_empty());

    // A LarOS session is not an app sign-in, even in the app's cookie.
    let parent = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let raw = f
        .request(visit("GET", APP, "/").header(header::COOKIE, parent.replacen("lar_session", "lar_gate", 1)))
        .await;
    assert_eq!(raw.status(), StatusCode::FOUND);
}

#[tokio::test]
async fn a_session_from_home_does_not_work_on_the_public_address() {
    let f = Fixture::new().await;
    let home = SessionToken::from_bytes([77; 32]);
    f.sessions
        .add_parent(&home, Role::Admin, f.clock.now() + Duration::from_secs(600));
    let cookie = format!("lar_session={}", URL_SAFE_NO_PAD.encode(home.as_bytes()));
    let path = "/api/test/session";
    let outside = f
        .request(visit("GET", LAR, path).header(header::COOKIE, &cookie))
        .await;
    assert_eq!(outside.status(), StatusCode::UNAUTHORIZED);
    let opening = start(&f, APP, "/", None).await;
    let entry = f
        .request(visit("GET", LAR, &opening.entry).header(header::COOKIE, &cookie))
        .await;
    assert!(location(&entry).starts_with("/open-app?"));
    let at_home = req("GET", LAR, path)
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        f.router(false).oneshot(at_home).await.unwrap().status(),
        StatusCode::OK
    );

    // And the other way round.
    let public = f.parent_cookie(Role::Admin, Duration::from_secs(600));
    let brought_home = req("GET", LAR, path)
        .header(header::COOKIE, public)
        .body(Body::empty())
        .unwrap();
    let refused = f.router(false).oneshot(brought_home).await.unwrap();
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
}
