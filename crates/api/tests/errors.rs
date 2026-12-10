#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

//! The error body: a broken rule answers with its own `code`, its `params`
//! and the status of its kind; other errors keep the generic codes.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use http_body_util::BodyExt;
use lar_api::ApiError;
use lar_domain::DomainError;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn answer(error: fn() -> DomainError) -> (StatusCode, Value) {
    let app = Router::new().route(
        "/",
        get(move || async move { Err::<(), ApiError>(error().into()) }),
    );
    let res = app
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn a_conflict_rule_answers_409_with_its_code_and_params() {
    let (status, body) = answer(|| {
        DomainError::conflict("app_port_in_use", "port 8080 is already in use, try 8083")
            .with("port", 8080)
            .with("suggestion", 8083)
    })
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body,
        json!({
            "error": "port 8080 is already in use, try 8083",
            "code": "app_port_in_use",
            "params": { "port": "8080", "suggestion": "8083" }
        })
    );
}

#[tokio::test]
async fn an_invalid_rule_answers_400_and_omits_empty_params() {
    let (status, body) =
        answer(|| DomainError::invalid("app_web_path_relative", "the web path must start with /")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body,
        json!({ "error": "the web path must start with /", "code": "app_web_path_relative" })
    );
}

#[tokio::test]
async fn an_unavailable_rule_answers_503_with_its_code() {
    let (status, body) =
        answer(|| DomainError::unavailable_rule("updates_disabled", "updates are off")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        body,
        json!({ "error": "updates are off", "code": "updates_disabled" })
    );
}

#[tokio::test]
async fn plain_errors_keep_the_generic_code() {
    let (status, body) = answer(|| DomainError::Invalid("bad".into())).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, json!({ "error": "bad", "code": "invalid" }));
}
