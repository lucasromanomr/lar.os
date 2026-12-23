//! Redacts request previews before an approval can store or expose them.

mod compose;
mod key;
mod url;

use serde_json::{Map, Value};

const HIDDEN: &str = "[hidden]";

pub(super) fn path(target: &str) -> String {
    let Some((path, query)) = target.split_once('?') else {
        return target.to_owned();
    };
    format!(
        "{path}?{}",
        query_preview(query).unwrap_or_else(|| HIDDEN.to_owned())
    )
}

fn query_preview(query: &str) -> Option<String> {
    let mut preview = String::with_capacity(query.len());
    for (index, pair) in query.split('&').enumerate() {
        if index > 0 {
            preview.push('&');
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let decoded_name = decode_query(name)?;
        decode_query(value)?;
        preview.push_str(name);
        if pair.contains('=') {
            preview.push('=');
            preview.push_str(if key::secret(&decoded_name) { HIDDEN } else { value });
        }
    }
    Some(preview)
}

fn decode_query(part: &str) -> Option<String> {
    let mut bytes = part.bytes();
    let mut decoded = Vec::with_capacity(part.len());
    while let Some(byte) = bytes.next() {
        decoded.push(match byte {
            b'%' => hex(bytes.next()?)? * 16 + hex(bytes.next()?)?,
            b'+' => b' ',
            b'#' => return None,
            other => other,
        });
    }
    String::from_utf8(decoded).ok()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub(super) fn body(target: &str, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    let route = target.split_once('?').map_or(target, |(path, _)| path);
    Some(json_preview(route, bytes).unwrap_or_else(|| HIDDEN.to_owned()))
}

fn json_preview(route: &str, bytes: &[u8]) -> Option<String> {
    if matches!(
        route,
        "/api/v1/files/text" | "/api/v1/files/upload" | "/api/v1/settings/wallpaper"
    ) || route.starts_with("/api/v1/files/uploads/")
    {
        return None;
    }
    // serde_json's default recursion limit rejects excessively nested input.
    let mut value: Value = serde_json::from_slice(bytes).ok()?;
    if value.is_string() {
        return None;
    }
    redact_json(&mut value, route);
    serde_json::to_string(&value).ok()
}

fn redact_json(value: &mut Value, route: &str) {
    match value {
        Value::Object(fields) => redact_fields(fields, route),
        Value::Array(items) => {
            for item in items {
                redact_json(item, route);
            }
        }
        Value::String(text) => {
            if let Some(preview) = url::preview(text, false) {
                *text = preview;
            }
        }
        _ => {}
    }
}

fn redact_fields(fields: &mut Map<String, Value>, route: &str) {
    let secret_pair = ["name", "key"]
        .iter()
        .filter_map(|name| fields.get(*name).and_then(Value::as_str))
        .any(key::secret);
    for (name, value) in fields {
        if key::secret(name)
            || (name == "value" && secret_pair)
            || (matches!(name.as_str(), "config" | "key") && route.starts_with("/api/v1/wireguard"))
            || (name == "file" && route.starts_with("/api/v1/settings-transfer"))
        {
            if !matches!(value, Value::Null | Value::Bool(_)) {
                *value = hidden();
            }
        } else {
            match name.as_str() {
                "env" | "environment" => redact_environment(value),
                "compose" | "yaml" => {
                    *value = Value::String(
                        value
                            .as_str()
                            .and_then(compose::preview)
                            .unwrap_or_else(|| HIDDEN.to_owned()),
                    );
                }
                "url" if route.starts_with("/api/v1/notifications/channels") && !value.is_null() => {
                    *value = Value::String(
                        value
                            .as_str()
                            .and_then(|text| url::preview(text, true))
                            .unwrap_or_else(|| HIDDEN.to_owned()),
                    );
                }
                _ => redact_json(value, route),
            }
        }
    }
}

fn redact_environment(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for value in fields.values_mut() {
                *value = hidden();
            }
        }
        Value::Array(items) => {
            for item in items {
                match item {
                    Value::Object(fields) => {
                        for (name, value) in fields {
                            if !matches!(name.as_str(), "name" | "key" | "service") || !value.is_string() {
                                *value = hidden();
                            }
                        }
                    }
                    Value::String(text) => {
                        *text = text
                            .split_once('=')
                            .map_or_else(|| HIDDEN.to_owned(), |(name, _)| format!("{name}={HIDDEN}"));
                    }
                    _ => *item = hidden(),
                }
            }
        }
        Value::Null => {}
        _ => *value = hidden(),
    }
}

fn hidden() -> Value {
    HIDDEN.into()
}

#[cfg(test)]
mod tests;
