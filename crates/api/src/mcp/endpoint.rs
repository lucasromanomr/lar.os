//! The HTTP side of MCP (Streamable HTTP, JSON answers only): one JSON-RPC message per `POST`.

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::{HOST, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use super::forward::LarTools;
use crate::auth::Reach;

use super::{INFO, McpState};

/// `POST /api/v1/mcp`: answers the message; a notification gets `202 Accepted` and no body.
pub async fn handle(
    State(state): State<McpState>,
    reach: Reach,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // A browser page from another site must not drive the server (DNS rebinding).
    if !same_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let message: Value = match serde_json::from_slice(&body) {
        Ok(message) => message,
        Err(_) => {
            return reply(lar_mcp::error_reply(
                Value::Null,
                lar_mcp::PARSE_ERROR,
                "not JSON",
            ));
        }
    };
    if message.is_array() {
        return reply(lar_mcp::error_reply(
            Value::Null,
            lar_mcp::INVALID_REQUEST,
            "batches are not supported",
        ));
    }
    let tools = LarTools {
        api: state.api,
        headers,
        reach,
    };
    match lar_mcp::handle(&message, &tools, &INFO).await {
        Some(answer) => reply(answer),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// `GET`/`DELETE`: this server keeps no stream and no session.
pub async fn no_stream() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

fn reply(answer: Value) -> Response {
    Json(answer).into_response()
}

/// No `Origin` (an MCP client, `curl`) or one naming this very host.
fn same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let host = headers.get(HOST).and_then(|v| v.to_str().ok());
    let origin_host = origin.split_once("://").map(|(_, rest)| rest);
    host.is_some() && origin_host == host
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn only_this_host_or_no_browser() {
        let mut headers = HeaderMap::new();
        assert!(same_origin(&headers));
        headers.insert(HOST, HeaderValue::from_static("laros.local:3000"));
        headers.insert(ORIGIN, HeaderValue::from_static("http://laros.local:3000"));
        assert!(same_origin(&headers));
        headers.insert(ORIGIN, HeaderValue::from_static("https://evil.example"));
        assert!(!same_origin(&headers));
    }
}
