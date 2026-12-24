//! Runs a tool's REST call through the signed-in API with the caller's own credentials.

use axum::Router;
use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, USER_AGENT};
use axum::http::{HeaderMap, Request, StatusCode};
use lar_mcp::{Tool, ToolHost, ToolResult};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::args::{Call, Payload, Reply};
use super::{act_tools, manage_tools, read_tools};
use crate::approvals::APPROVAL_HEADER;
use crate::auth::Reach;
use crate::files::download::MODIFIED_HEADER;

/// Biggest API answer handed to the model; more would flood its context anyway.
const MAX_ANSWER: usize = 512 * 1024;

/// The LarOS tools for one MCP request: the API and the headers that sign the caller in.
pub struct LarTools {
    pub api: Router,
    pub headers: HeaderMap,
    /// Where the caller is: its session only works there.
    pub reach: Reach,
}

impl ToolHost for LarTools {
    fn tools(&self) -> Vec<Tool> {
        let mut all = read_tools::tools();
        all.extend(act_tools::tools());
        all
    }

    async fn call(&self, name: &str, arguments: Value) -> ToolResult {
        let call = read_tools::request(name, &arguments).or_else(|| act_tools::request(name, &arguments));
        match call {
            Some(Ok(call)) => self.run(call, approval_id(&arguments)).await,
            Some(Err(problem)) => ToolResult::error(problem),
            None => ToolResult::error(format!("unknown tool {name}")),
        }
    }
}

impl LarTools {
    async fn run(&self, call: Call, approval: Option<i64>) -> ToolResult {
        let mut request = Request::builder()
            .method(call.method)
            .uri(&call.uri)
            .extension(self.reach);
        if let Some(id) = approval {
            request = request.header(APPROVAL_HEADER, id);
        }
        // Only what signs the caller in travels on; the API checks it again.
        for name in [AUTHORIZATION, COOKIE, USER_AGENT] {
            if let Some(value) = self.headers.get(&name) {
                request = request.header(name, value);
            }
        }
        let body = match call.body {
            Some(Payload::Json(value)) => {
                request = request.header(CONTENT_TYPE, "application/json");
                Body::from(value.to_string())
            }
            Some(Payload::Text(text)) => {
                request = request.header(CONTENT_TYPE, "text/plain; charset=utf-8");
                Body::from(text)
            }
            None => Body::empty(),
        };
        let Ok(request) = request.body(body) else {
            return ToolResult::error("could not build the request");
        };
        let Ok(response) = self.api.clone().oneshot(request).await;
        let status = response.status();
        if status.is_success() && call.reply == Reply::TextFile {
            let modified = response.headers().get(MODIFIED_HEADER).cloned();
            let Ok(bytes) = axum::body::to_bytes(response.into_body(), manage_tools::TEXT_LIMIT).await else {
                return ToolResult::error("the file is larger than 48 KiB; open it in Files");
            };
            let Ok(text) = std::str::from_utf8(&bytes) else {
                return ToolResult::error("the file is not UTF-8 text");
            };
            if text.contains('\0') {
                return ToolResult::error("the file contains binary data");
            }
            let modified = modified.as_ref().and_then(|header| header.to_str().ok());
            return ToolResult::json(json!({ "text": text, "modified": modified }));
        }
        let Ok(bytes) = axum::body::to_bytes(response.into_body(), MAX_ANSWER).await else {
            return ToolResult::error(
                "the answer is too large; narrow the request (a smaller folder, fewer lines)",
            );
        };
        let mut answer: Value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&bytes) }));
        if status.is_success()
            && call.reply == Reply::AppSettings
            && let Some(settings) = answer.as_object_mut()
        {
            let values = if call.method == "PATCH" {
                settings.get_mut("settings").and_then(Value::as_object_mut)
            } else {
                Some(settings)
            };
            if let Some(values) = values {
                values.remove("env");
                values.remove("labels");
            }
        }
        outcome(status, answer)
    }
}

/// The `approval_id` argument, as a number or as text holding one.
fn approval_id(arguments: &Value) -> Option<i64> {
    let value = arguments.get("approval_id")?;
    value.as_i64().or_else(|| value.as_str()?.trim().parse().ok())
}

/// The tool result of an API answer.
fn outcome(status: StatusCode, answer: Value) -> ToolResult {
    if status.is_success() {
        return match answer {
            Value::Object(_) => ToolResult::json(answer),
            Value::Null => ToolResult::json(json!({ "done": true })),
            // Lists and plain values are wrapped so `structuredContent` stays an object.
            other => ToolResult::json(json!({ "result": other })),
        };
    }
    let code = answer.get("code").and_then(Value::as_str).unwrap_or("error");
    let error = answer
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or("the request failed");
    let params = answer.get("params").map(|p| format!(" {p}")).unwrap_or_default();
    ToolResult::error(format!(
        "LarOS refused ({} {code}): {error}{params}",
        status.as_u16()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_approval_id_as_number_or_text() {
        assert_eq!(approval_id(&json!({ "approval_id": 4 })), Some(4));
        assert_eq!(approval_id(&json!({ "approval_id": " 5" })), Some(5));
        assert_eq!(approval_id(&json!({ "approval_id": "x" })), None);
        assert_eq!(approval_id(&json!({})), None);
    }

    #[test]
    fn wraps_answers_and_explains_refusals() {
        assert_eq!(
            outcome(StatusCode::OK, json!([1])).structured,
            Some(json!({ "result": [1] }))
        );
        assert_eq!(
            outcome(StatusCode::NO_CONTENT, Value::Null).structured,
            Some(json!({ "done": true }))
        );
        let refused = outcome(
            StatusCode::FORBIDDEN,
            json!({ "error": "this API token can only read", "code": "api_token_read_only" }),
        );
        assert!(refused.is_error);
        assert_eq!(
            refused.text,
            "LarOS refused (403 api_token_read_only): this API token can only read"
        );
    }
}
