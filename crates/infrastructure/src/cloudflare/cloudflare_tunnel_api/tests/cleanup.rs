//! Idempotent cleanup of deleted Cloudflare resources.

use super::*;

#[tokio::test]
async fn missing_tunnel_is_typed_without_matching_the_response_text() {
    let unrelated = r#"{"success":false,"errors":[{"code":99999,"message":"Tunnel not found"}]}"#;
    let (base, seen) = fake_api(vec![
        (404, "gone"),
        (400, unrelated),
        (403, unrelated),
        (503, unrelated),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let error = api
        .remove_wildcard_ingress(&token(), &tunnel(), "*.example.com", "http://127.0.0.1:3000")
        .await
        .unwrap_err();
    assert!(matches!(error, DomainError::NotFound(_)));
    for code in [
        None,
        Some("cloudflare_token_permission"),
        Some("cloudflare_unreachable"),
    ] {
        let error = api
            .remove_wildcard_ingress(&token(), &tunnel(), "*.example.com", "http://127.0.0.1:3000")
            .await
            .unwrap_err();
        assert!(!matches!(error, DomainError::NotFound(_)));
        assert_eq!(error.code(), code);
    }
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 4);
    assert!(seen.iter().all(|request| request.starts_with("GET ")));
}

#[tokio::test]
async fn a_disappearing_tunnel_is_typed_even_on_the_config_write() {
    let (base, _) = fake_api(vec![
        (200, r#"{"success":true,"result":{"config":{"ingress":[{"hostname":"*.example.com","service":"http://127.0.0.1:3000"},{"service":"http_status:404"}]}}}"#),
        (404, "gone"),
    ]).await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let error = api
        .remove_wildcard_ingress(&token(), &tunnel(), "*.example.com", "http://127.0.0.1:3000")
        .await
        .unwrap_err();
    assert!(matches!(error, DomainError::NotFound(_)));
}

#[tokio::test]
async fn record_cleanup_only_ignores_verified_absence() {
    let absent = r#"{"success":false,"errors":[{"code":81044,"message":"missing"}]}"#;
    let (base, _) = fake_api(vec![
        (404, "gone"),
        (400, absent),
        (
            400,
            r#"{"success":false,"errors":[{"code":99999,"message":"Record not found"}]}"#,
        ),
        (403, absent),
        (503, absent),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    for _ in 0..2 {
        api.delete_record(&token(), "z1", "r1").await.unwrap();
    }
    let unexpected = api.delete_record(&token(), "z1", "r1").await.unwrap_err();
    assert!(matches!(unexpected, DomainError::External { .. }));
    for code in ["cloudflare_token_permission", "cloudflare_unreachable"] {
        let error = api.delete_record(&token(), "z1", "r1").await.unwrap_err();
        assert_eq!(error.code(), Some(code));
    }
}
