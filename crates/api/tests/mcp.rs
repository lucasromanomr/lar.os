#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use axum::body::Body;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::routing::{get, post};
use axum::{Json, Router};
use http_body_util::BodyExt;
use lar_api::ApiError;
use lar_api::mcp::{self, McpState};
use lar_domain::DomainError;
use serde_json::{Value, json};
use std::collections::HashMap;
use tower::ServiceExt;

/// A stand-in for the signed-in API: answers only callers that bring a bearer.
fn api() -> Router {
    Router::new()
        .route(
            "/api/v1/apps",
            get(|h: HeaderMap| async move { signed(&h).map(|()| Json(json!([{ "id": "jellyfin" }]))) }),
        )
        .route(
            "/api/v1/apps/{id}/{action}",
            post(
                |h: HeaderMap, Path((id, action)): Path<(String, String)>| async move {
                    signed(&h)?;
                    if id == "locked" {
                        return Err(ApiError(DomainError::conflict(
                            "app_locked",
                            "this app is locked",
                        )));
                    }
                    Ok(Json(json!({ "id": id, "action": action })))
                },
            ),
        )
        .route(
            "/api/v1/files/list",
            get(|Query(q): Query<HashMap<String, String>>| async move { Json(json!({ "path": q["path"] })) }),
        )
}

fn signed(headers: &HeaderMap) -> Result<(), ApiError> {
    match headers.get(header::AUTHORIZATION) {
        Some(v) if v == "Bearer lar_test" => Ok(()),
        _ => Err(ApiError(DomainError::Unauthorized)),
    }
}

fn app() -> Router {
    Router::new().nest(mcp::PATH, mcp::routes(McpState { api: api() }))
}

async fn rpc(body: Value, origin: Option<&str>) -> (StatusCode, Value) {
    let mut req = Request::post(mcp::PATH)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, "Bearer lar_test")
        .header(header::HOST, "laros.local");
    if let Some(origin) = origin {
        req = req.header(header::ORIGIN, origin);
    }
    let res = app()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn call(name: &str, arguments: Value) -> Value {
    let (status, reply) = rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } }), None).await;
    assert_eq!(status, StatusCode::OK);
    reply["result"].clone()
}

#[tokio::test]
async fn introduces_itself_and_lists_its_tools() {
    let (_, init) = rpc(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }), None).await;
    assert_eq!(init["result"]["serverInfo"]["name"], "laros");
    let (_, list) = rpc(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }), None).await;
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for name in [
        "list_apps",
        "get_app_logs",
        "list_files",
        "control_app",
        "uninstall_app",
    ] {
        assert!(names.contains(&name), "{name}");
    }
    let uninstall = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "uninstall_app")
        .unwrap();
    assert_eq!(uninstall["annotations"]["destructiveHint"], true);
}

#[tokio::test]
async fn tools_call_the_api_as_the_caller() {
    assert_eq!(
        call("list_apps", json!({})).await["structuredContent"]["result"][0]["id"],
        "jellyfin"
    );
    let done = call("control_app", json!({ "app": "jellyfin", "action": "restart" })).await;
    assert_eq!(
        done["structuredContent"],
        json!({ "id": "jellyfin", "action": "restart" })
    );
    let listed = call("list_files", json!({ "path": "Media/Movies & Shows" })).await;
    assert_eq!(listed["structuredContent"]["path"], "Media/Movies & Shows");
}

#[tokio::test]
async fn refusals_and_bad_arguments_come_back_as_tool_errors() {
    let refused = call("control_app", json!({ "app": "locked", "action": "stop" })).await;
    assert_eq!(refused["isError"], true);
    assert!(
        refused["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("409 app_locked")
    );
    let bad = call("control_app", json!({ "app": "jellyfin", "action": "explode" })).await;
    assert_eq!(bad["isError"], true);
    let missing = call("get_app_logs", json!({})).await;
    assert_eq!(missing["isError"], true);
}

#[tokio::test]
async fn speaks_only_json_rpc_over_post_from_this_host() {
    let (status, _) = rpc(
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, _) = rpc(
        json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }),
        Some("https://evil.example"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, batch) = rpc(json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]), None).await;
    assert_eq!(batch["error"]["code"], lar_mcp::INVALID_REQUEST);
    let get = Request::get(mcp::PATH).body(Body::empty()).unwrap();
    assert_eq!(
        app().oneshot(get).await.unwrap().status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
}
