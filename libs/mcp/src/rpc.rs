//! JSON-RPC 2.0 envelopes.

use serde_json::{Value, json};

/// The message is not JSON.
pub const PARSE_ERROR: i64 = -32700;
/// The JSON is not a JSON-RPC request.
pub const INVALID_REQUEST: i64 = -32600;
/// No such method.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// The method's parameters are wrong.
pub const INVALID_PARAMS: i64 = -32602;

/// A JSON-RPC error reply for `id` (`null` when the request could not be read).
pub fn error_reply(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// A request or notification, borrowed from the message.
pub(crate) struct Request<'a> {
    pub id: Option<Value>,
    pub method: &'a str,
    pub params: &'a Value,
}

static EMPTY: Value = Value::Null;

impl<'a> Request<'a> {
    /// Reads the envelope; a bad one becomes the error reply to send.
    pub fn parse(message: &'a Value) -> Result<Self, Value> {
        let id = message.get("id").cloned();
        let bad = |why: &str| error_reply(id.clone().unwrap_or(Value::Null), INVALID_REQUEST, why);
        if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err(bad("not a JSON-RPC 2.0 message"));
        }
        if id
            .as_ref()
            .is_some_and(|id| !(id.is_string() || id.is_i64() || id.is_u64()))
        {
            return Err(bad("id must be a string or an integer"));
        }
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("missing method"))?;
        Ok(Self {
            id,
            method,
            params: message.get("params").unwrap_or(&EMPTY),
        })
    }
}
