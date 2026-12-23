//! Requests keep the OAuth bearer on the configured API origin and redact errors.

use super::*;

#[tokio::test]
async fn a_successful_envelope_cannot_override_the_response_status() {
    let (base, _) = fake_api(vec![(
        400,
        r#"{"success":true,"result":[{"id":"z1","name":"example.com"}]}"#,
    )])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    assert!(api.zones(&token()).await.is_err());
}

#[tokio::test]
async fn temporary_errors_do_not_include_provider_text() {
    let (base, _) = fake_api(vec![
        (200, "fixture-response-value"),
        (503, "fixture-response-value"),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    for reason in ["invalid API response", "API request failed"] {
        let error = api.zones(&token()).await.unwrap_err();
        assert_eq!(error.code(), Some("cloudflare_unreachable"));
        assert_eq!(error.to_string(), reason);
    }
}
