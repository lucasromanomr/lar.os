//! Redacts JSON values and tracks whether the request can be reviewed.

use serde_json::{Map, Value};

use super::{Completeness, HIDDEN, compose, key, text, url};
use Completeness::{Complete, Incomplete, SensitiveIncomplete};

pub(super) fn preview(route: &str, bytes: &[u8]) -> (String, Completeness) {
    // serde_json's default recursion limit rejects excessively nested input.
    let Ok(mut value) = serde_json::from_slice::<Value>(bytes) else {
        return (HIDDEN.to_owned(), SensitiveIncomplete);
    };
    if !matches!(value, Value::Array(_) | Value::Object(_)) {
        return (HIDDEN.to_owned(), SensitiveIncomplete);
    }
    let mut status = Complete;
    redact(&mut value, route, false, &mut status);
    match serde_json::to_string(&value) {
        Ok(preview) => (preview, status),
        Err(_) => (HIDDEN.to_owned(), Incomplete),
    }
}

fn redact(value: &mut Value, route: &str, decision: bool, status: &mut Completeness) {
    match value {
        Value::Object(fields) => {
            if fields.keys().any(|name| !super::visible_location(name)) {
                *status = Incomplete;
                *value = hidden();
            } else {
                redact_fields(fields, route, decision, status);
            }
        }
        Value::Array(items) => {
            for item in items {
                redact(item, route, decision, status);
            }
        }
        Value::String(value) => {
            if text::has_controls(value) || (decision && !super::visible_location(value)) {
                *status = Incomplete;
                *value = HIDDEN.to_owned();
            } else if let Some(preview) = url::preview(value, false) {
                if decision && preview != value.trim() {
                    *status = Incomplete;
                }
                *value = preview;
            }
        }
        _ => {}
    }
}

fn redact_fields(fields: &mut Map<String, Value>, route: &str, decision: bool, status: &mut Completeness) {
    let secret_pair = ["name", "key"]
        .iter()
        .filter_map(|name| fields.get(*name).and_then(Value::as_str))
        .any(key::secret);
    for (name, value) in fields {
        let is_decision = decision || key::decision(name);
        let secret = key::secret(name)
            || (name == "value" && secret_pair)
            || (matches!(name.as_str(), "config" | "key") && route.starts_with("/api/v1/wireguard"))
            || (name == "file" && route.starts_with("/api/v1/settings-transfer"));
        match name.as_str() {
            "compose" | "yaml" => {
                let Some(preview) = value.as_str().and_then(compose::preview) else {
                    *status = Incomplete;
                    *value = hidden();
                    continue;
                };
                *value = preview.into();
            }
            "env" | "environment" if !is_decision => redact_environment(value, status),
            "url" | "iconUrl" | "icon_url" if value.is_string() => {
                typed_url(
                    value,
                    route == "/api/v1/notifications/channels" && name == "url",
                    status,
                );
            }
            "target" if route.starts_with("/api/v1/gateway/routes") && value.is_string() => {
                typed_url(value, false, status);
            }
            "secret" if route == "/api/v1/ddns" && value.as_str().is_some_and(|s| s.trim().is_empty()) => {}
            _ if secret && !matches!(value, Value::Null | Value::Bool(_)) => {
                if is_decision {
                    *status = Incomplete;
                }
                *value = hidden();
            }
            _ => redact(value, route, is_decision, status),
        }
    }
}

fn typed_url(value: &mut Value, webhook: bool, status: &mut Completeness) {
    let Value::String(source) = value else {
        return;
    };
    if text::ambiguous(source) {
        *status = (*status).max(SensitiveIncomplete);
        *value = hidden();
    } else if let Some(preview) = url::field(source, webhook) {
        *value = preview.into();
    } else {
        if url::may_have_credentials(source) {
            *status = (*status).max(SensitiveIncomplete);
        }
        let masked = text::mask(source);
        if masked != source.as_str() {
            *value = masked.into_owned().into();
        }
    }
}

fn redact_environment(value: &mut Value, status: &mut Completeness) {
    match value {
        Value::Object(fields) => {
            if fields.keys().any(|name| !super::visible_location(name)) {
                *status = Incomplete;
                *value = hidden();
                return;
            }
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
                            } else if !value.as_str().is_some_and(super::visible_location) {
                                *status = Incomplete;
                                *value = hidden();
                            }
                        }
                    }
                    Value::String(text) => {
                        let (name, assigned) = text
                            .split_once('=')
                            .map_or((text.as_str(), false), |(name, _)| (name, true));
                        if !super::visible_location(name) {
                            *status = Incomplete;
                            *text = HIDDEN.to_owned();
                        } else if assigned {
                            *text = format!("{name}={HIDDEN}");
                        }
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
