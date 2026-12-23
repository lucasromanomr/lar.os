//! Protocol tests against HTTP fixtures on loopback only.

#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::{HeaderMap, header};
use axum::response::IntoResponse;
use axum::routing::post;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::*;

const CALLBACK: &str = "https://callback.example.com/connect/cloudflare/";
const ACCESS: &str = "fixture.bearer~+/=";
const REFRESH: &str = "fixture+refresh/=";
const TOKENS: &str =
    r#"{"access_token":"fixture.bearer~+/=","refresh_token":"fixture+refresh/=","expires_in":3600}"#;

async fn fixture(app: Router) -> (CloudflareOAuthHttp, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = CloudflareOAuthHttp::new(CloudflareOAuthConfig {
        client_id: "fixture-client".into(),
        redirect_uri: CALLBACK.into(),
        issuer: "https://issuer.example.com".into(),
        authorization_url: format!("{base}/auth").parse().unwrap(),
        token_url: format!("{base}/token").parse().unwrap(),
        revoke_url: format!("{base}/revoke").parse().unwrap(),
    })
    .unwrap();
    (client, server)
}

fn form(raw: &str) -> HashMap<String, String> {
    let url = Url::parse(&format!("https://example.com/?{raw}")).unwrap();
    url.query_pairs().into_owned().collect()
}

#[tokio::test]
async fn public_client_sends_pkce_and_revoke_forms_without_authorization_headers() {
    let forms = Arc::new(Mutex::new(Vec::new()));
    let capture = |forms: Arc<Mutex<Vec<HashMap<String, String>>>>| {
        move |headers: HeaderMap, body: String| async move {
            assert!(!headers.contains_key(header::AUTHORIZATION));
            assert_eq!(headers[header::CONTENT_TYPE], "application/x-www-form-urlencoded");
            forms.lock().unwrap().push(form(&body));
            TOKENS
        }
    };
    let (client, task) = fixture(
        Router::new()
            .route("/token", post(capture(forms.clone())))
            .route("/revoke", post(capture(forms.clone()))),
    )
    .await;
    let url = Url::parse(&client.authorization_url("challenge", "fixture-state")).unwrap();
    let params: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(params["code_challenge_method"], "S256");
    assert_eq!(params["code_challenge"], "challenge");
    assert_eq!(params["response_type"], "code");
    assert_eq!(params["scope"], OAUTH_SCOPES.join(" "));
    assert_eq!(params["redirect_uri"], CALLBACK);
    let tokens = client.exchange("fixture+code", "fixture-verifier").await.unwrap();
    assert_eq!(tokens.access.expose(), ACCESS);
    assert_eq!(tokens.lifetime, Duration::from_secs(3600));
    let refresh = tokens.refresh.unwrap();
    assert!(matches!(
        client.refresh(&refresh).await.unwrap(),
        RefreshOutcome::Rotated(_)
    ));
    client.revoke(&refresh).await.unwrap();

    let forms = forms.lock().unwrap();
    assert!(
        forms
            .iter()
            .all(|form| !form.contains_key("client_secret") && form["client_id"] == "fixture-client")
    );
    assert_eq!(forms[0]["grant_type"], "authorization_code");
    assert_eq!(forms[0]["redirect_uri"], CALLBACK);
    assert_eq!(forms[0]["code_verifier"], "fixture-verifier");
    assert_eq!(forms[0]["code"], "fixture+code");
    assert_eq!(forms[1]["grant_type"], "refresh_token");
    assert_eq!(forms[1]["refresh_token"], REFRESH);
    assert_eq!(forms[2]["token_type_hint"], "refresh_token");
    assert_eq!(forms[2]["token"], REFRESH);
    task.abort();
}

#[tokio::test]
async fn only_an_explicit_400_invalid_grant_forces_reconnection() {
    for (status, body, invalid) in [
        (StatusCode::BAD_REQUEST, r#"{"error":"invalid_grant"}"#, true),
        (
            StatusCode::BAD_REQUEST,
            r#"{"error":"invalid_request","error_description":"fixture-echo"}"#,
            false,
        ),
        (StatusCode::BAD_REQUEST, "invalid_grant", false),
        (StatusCode::BAD_REQUEST, r#"["invalid_grant"]"#, false),
        (StatusCode::UNAUTHORIZED, r#"{"error":"invalid_grant"}"#, false),
        (
            StatusCode::TOO_MANY_REQUESTS,
            r#"{"error":"invalid_grant"}"#,
            false,
        ),
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            r#"{"error":"invalid_grant"}"#,
            false,
        ),
    ] {
        let (client, task) =
            fixture(Router::new().route("/token", post(move || async move { (status, body) }))).await;
        let result = client.refresh(&RefreshToken::parse(REFRESH).unwrap()).await;
        if invalid {
            assert!(matches!(result, Ok(RefreshOutcome::InvalidGrant)));
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.code(), Some("cloudflare_oauth_unavailable"));
            assert!(!format!("{error:?}").contains("fixture-echo"));
        }
        task.abort();
    }
}

#[tokio::test]
async fn token_response_is_bounded_and_redirects_are_not_followed() {
    let body = format!(
        r#"{{"access_token":"{ACCESS}","expires_in":3600,"ignored":"{}"}}"#,
        "x".repeat(MAX_BODY)
    );
    let (client, task) = fixture(
        Router::new()
            .route(
                "/token",
                post(move |headers: HeaderMap| {
                    let body = body.clone();
                    async move {
                        if headers.contains_key("x-fixture-long-body") {
                            return body.into_response();
                        }
                        (
                            StatusCode::TEMPORARY_REDIRECT,
                            [(header::LOCATION, "/redirected")],
                        )
                            .into_response()
                    }
                }),
            )
            .route("/redirected", post(|| async { TOKENS })),
    )
    .await;
    let refresh = RefreshToken::parse(REFRESH).unwrap();
    assert!(client.refresh(&refresh).await.is_err());
    let response = client
        .http
        .post(client.config.token_url.clone())
        .header("x-fixture-long-body", "1")
        .send()
        .await
        .unwrap();
    assert!(bounded_body(response).await.is_err());
    task.abort();
}

#[tokio::test]
async fn a_transport_error_is_temporary() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let unreachable = format!("http://{}/token", listener.local_addr().unwrap());
    drop(listener);
    let (mut client, task) = fixture(Router::new()).await;
    client.config.token_url = unreachable.parse().unwrap();
    assert_eq!(
        client
            .refresh(&RefreshToken::parse(REFRESH).unwrap())
            .await
            .unwrap_err()
            .code(),
        Some("cloudflare_oauth_unavailable"),
    );
    task.abort();
}
