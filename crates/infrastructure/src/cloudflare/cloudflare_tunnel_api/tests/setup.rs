//! App-address setup using a fake Cloudflare HTTP server.

use super::*;

#[tokio::test]
async fn distinguishes_cloudflare_permissions_from_unavailability_for_setup_reads() {
    let (base, _) = fake_api(vec![
        (403, "forbidden"),
        (
            401,
            r#"{"success":false,"errors":[{"code":10000,"message":"Authentication error"}]}"#,
        ),
        (
            400,
            r#"{"success":false,"errors":[{"code":10000,"message":"Authentication error"}]}"#,
        ),
        (503, "unavailable"),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let token = token();
    let tunnel = tunnel();
    for error in [
        api.setup_zones(&token).await.unwrap_err(),
        api.records_at(&token, "z1", "laros.example.com")
            .await
            .unwrap_err(),
        api.ingress(&token, &tunnel).await.unwrap_err(),
    ] {
        assert_eq!(error.code(), Some("cloudflare_token_permission"));
    }
    assert_eq!(
        api.zones(&token).await.unwrap_err().code(),
        Some("cloudflare_unreachable")
    );
}

#[tokio::test]
async fn setup_lists_every_zone_and_considers_every_record_at_the_name() {
    let (base, seen) = fake_api(vec![
        (200, r#"{"success":true,"result":[{"id":"z1","name":"example.com"}],"result_info":{"total_pages":2}}"#),
        (200, r#"{"success":true,"result":[{"id":"z2","name":"other.example.com"}],"result_info":{"total_pages":2}}"#),
        (200, r#"{"success":true,"result":[{"id":"r1","name":"laros.example.com","type":"CNAME","content":"x.cfargotunnel.com","proxied":true}],"result_info":{"total_pages":2}}"#),
        (200, r#"{"success":true,"result":[{"id":"r2","name":"laros.example.com","type":"TXT","content":"other"}],"result_info":{"total_pages":2}}"#),
    ]).await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    assert_eq!(api.setup_zones(&token()).await.unwrap().len(), 2);
    assert_eq!(
        api.records_at(&token(), "z1", "laros.example.com")
            .await
            .unwrap()
            .len(),
        2
    );
    let seen = seen.lock().unwrap();
    assert!(seen[1].ends_with("&page=2"));
    assert!(seen[3].ends_with("&page=2"));
}

#[tokio::test]
async fn an_uncertain_setup_ingress_write_is_restored_if_cloudflare_applied_it() {
    let original = r#"{"success":true,"result":{"config":{"warp-routing":{"enabled":true}}}}"#;
    let changed = r#"{"success":true,"result":{"config":{"ingress":[{"hostname":"laros.example.com","service":"http://127.0.0.1:3000","id":"origin","originRequest":{}},{"service":"http_status:404"}],"warp-routing":{"enabled":true}}}}"#;
    let (base, seen) = fake_api(vec![
        (200, original),
        (200, original),
        (503, "uncertain"),
        (200, changed),
        (200, r#"{"success":true,"result":{}}"#),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let token = token();
    let tunnel = tunnel();
    let name = Hostname::parse("laros.example.com").unwrap();
    let edit = api
        .plan_app_ingress(
            &token,
            &tunnel,
            Some(&name),
            "*.example.com",
            "http://127.0.0.1:3000",
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        api.create_app_ingress(&token, &tunnel, &edit)
            .await
            .unwrap_err()
            .code(),
        Some("cloudflare_unreachable")
    );
    let seen = seen.lock().unwrap();
    let body: Value = serde_json::from_str(seen[4].splitn(3, ' ').last().unwrap()).unwrap();
    assert_eq!(
        body,
        json!({"config":{"ingress":[{"service":"http_status:404"}],"warp-routing":{"enabled":true}}})
    );
}

#[tokio::test]
async fn an_uncertain_dns_write_only_removes_the_record_with_its_ownership_comment() {
    let (base, seen) = fake_api(vec![
        (503, "uncertain"),
        (200, r#"{"success":true,"result":[{"id":"previous","name":"laros.example.com","type":"CNAME","content":"x.cfargotunnel.com","proxied":true},{"id":"created","name":"laros.example.com","type":"CNAME","content":"x.cfargotunnel.com","proxied":true,"comment":"LarOS tunnel publication (setup test)"}]}"#),
        (200, r#"{"success":true,"result":{}}"#),
    ]).await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let error = api
        .create_setup_record(
            &token(),
            "z1",
            "laros.example.com",
            "x.cfargotunnel.com",
            "LarOS tunnel publication (setup test)",
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("cloudflare_unreachable"));
    let seen = seen.lock().unwrap();
    assert_eq!(seen[2], "DELETE /zones/z1/dns_records/created");
    assert_eq!(seen.len(), 3);
}

#[tokio::test]
async fn setup_refusal_does_not_change_legacy_replacement() {
    let original = r#"{"success":true,"result":{"config":{"ingress":[{"hostname":"laros.example.com","path":"^/app","service":"http://localhost:5555"},{"service":"http_status:404"}]}}}"#;
    let (base, seen) = fake_api(vec![
        (200, original),
        (200, original),
        (200, r#"{"success":true,"result":{}}"#),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let token = token();
    let tunnel = tunnel();
    let name = Hostname::parse("laros.example.com").unwrap();
    let origin = "http://127.0.0.1:3000";
    let error = api
        .plan_app_ingress(&token, &tunnel, Some(&name), "*.example.com", origin)
        .await
        .unwrap_err();
    assert_eq!(error.code(), Some("app_addresses_name_ingress_taken"));
    assert_eq!(seen.lock().unwrap().len(), 1);
    api.add_ingress(&token, &tunnel, name.as_str(), origin)
        .await
        .unwrap();
    let seen = seen.lock().unwrap();
    let body: Value = serde_json::from_str(seen[2].splitn(3, ' ').last().unwrap()).unwrap();
    assert_eq!(
        body,
        json!({"config":{"ingress":[{"hostname":"laros.example.com","service":origin},{"service":"http_status:404"}]}})
    );
}
