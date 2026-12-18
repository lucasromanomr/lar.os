//! Reading tool arguments and building the REST call they map to.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;

/// Characters left as they are in a path segment or query value.
const KEEP: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

#[derive(Debug, Clone, PartialEq)]
pub enum Payload {
    Json(Value),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Reply {
    #[default]
    Json,
    TextFile,
    AppSettings,
}

/// One REST call a tool makes.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub method: &'static str,
    /// Path and query, already encoded.
    pub uri: String,
    pub body: Option<Payload>,
    pub reply: Reply,
}

impl Call {
    pub fn get(uri: String) -> Self {
        Self::new("GET", uri, None)
    }

    pub fn post(uri: String, body: Option<Value>) -> Self {
        Self::new("POST", uri, body.map(Payload::Json))
    }

    pub fn new(method: &'static str, uri: String, body: Option<Payload>) -> Self {
        Self {
            method,
            uri,
            body,
            reply: Reply::Json,
        }
    }

    pub fn replying(mut self, reply: Reply) -> Self {
        self.reply = reply;
        self
    }
}

/// A required text argument.
pub fn text<'a>(args: &'a Value, name: &str) -> Result<&'a str, String> {
    args.get(name)
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("argument `{name}` is required and must be text"))
}

pub fn id(args: &Value, name: &str) -> Result<i64, String> {
    args.get(name)
        .and_then(Value::as_i64)
        .filter(|id| *id > 0)
        .ok_or_else(|| format!("argument `{name}` must be a positive integer"))
}

pub fn path_query(base: &str, path: &str) -> String {
    with_query(base, &[("path", Some(path.to_owned()))])
}

/// An optional text argument; empty counts as missing.
pub fn opt_text<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str).filter(|v| !v.is_empty())
}

/// One percent-encoded path segment or query value.
pub fn enc(value: &str) -> String {
    utf8_percent_encode(value, KEEP).to_string()
}

/// `base` plus the given `name=value` pairs (missing values left out).
pub fn with_query(base: &str, pairs: &[(&str, Option<String>)]) -> String {
    let query: Vec<String> = pairs
        .iter()
        .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k}={}", enc(v))))
        .collect();
    if query.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{}", query.join("&"))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn encodes_segments_and_queries() {
        assert_eq!(enc("a b/../c"), "a%20b%2F..%2Fc");
        assert_eq!(
            with_query("/x", &[("q", Some("é&".into())), ("n", None)]),
            "/x?q=%C3%A9%26"
        );
        assert_eq!(with_query("/x", &[("n", None)]), "/x");
    }

    #[test]
    fn reads_arguments() {
        let args = json!({ "app": "jellyfin", "empty": "", "n": 3 });
        assert_eq!(text(&args, "app"), Ok("jellyfin"));
        assert!(text(&args, "empty").is_err());
        assert!(text(&args, "n").is_err());
        assert_eq!(opt_text(&args, "empty"), None);
    }
}
