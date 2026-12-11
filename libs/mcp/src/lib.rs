//! The server side of the Model Context Protocol, for tools only.
//!
//! [`handle`] answers one JSON-RPC 2.0 message: `initialize`, `ping`, `tools/list` and
//! `tools/call`. The transport and the tools themselves belong to the caller, through
//! [`ToolHost`].
#![warn(missing_docs)]

mod rpc;
mod tool;

use serde_json::{Value, json};

pub use rpc::{INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR, error_reply};
pub use tool::{Tool, ToolHost, ToolResult};

/// Protocol versions this server speaks, newest first.
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];

/// Who the server is, as `initialize` tells the client.
#[derive(Debug, Clone)]
pub struct ServerInfo {
    /// Machine name, e.g. `laros`.
    pub name: &'static str,
    /// Human title, e.g. `LarOS`.
    pub title: &'static str,
    /// Server version.
    pub version: &'static str,
    /// Advice for the model on how to use the tools.
    pub instructions: &'static str,
}

/// Answers one JSON-RPC message. `None` for a notification (no `id`), which gets no reply.
pub async fn handle<H: ToolHost>(message: &Value, host: &H, info: &ServerInfo) -> Option<Value> {
    let request = match rpc::Request::parse(message) {
        Ok(request) => request,
        Err(reply) => return Some(reply),
    };
    let id = request.id?;
    let result = match request.method {
        "initialize" => Ok(initialize(request.params, info)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": host.tools() })),
        "tools/call" => call(request.params, host).await,
        _ => Err((METHOD_NOT_FOUND, format!("unknown method {}", request.method))),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error_reply(id, code, &message),
    })
}

fn initialize(params: &Value, info: &ServerInfo) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    // Echo a version we speak; otherwise offer our newest and let the client decide.
    let version = asked
        .filter(|v| PROTOCOL_VERSIONS.contains(v))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": info.name, "title": info.title, "version": info.version },
        "instructions": info.instructions,
    })
}

async fn call<H: ToolHost>(params: &Value, host: &H) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((INVALID_PARAMS, "tools/call needs a tool name".to_owned()))?;
    if !host.tools().iter().any(|t| t.name == name) {
        return Err((INVALID_PARAMS, format!("unknown tool {name}")));
    }
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    if !arguments.is_object() {
        return Err((INVALID_PARAMS, "tool arguments must be an object".to_owned()));
    }
    Ok(host.call(name, arguments).await.into_json())
}

#[cfg(test)]
mod tests;
