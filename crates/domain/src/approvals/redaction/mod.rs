//! Redacts request previews before an approval can store or expose them.

mod compose;
mod json;
mod key;
mod text;
mod url;

const HIDDEN: &str = "[hidden]";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Completeness {
    Complete,
    SensitiveIncomplete,
    Incomplete,
}

pub(super) fn path(target: &str) -> (String, bool) {
    let (path, query) = target
        .split_once('?')
        .map_or((target, None), |(p, q)| (p, Some(q)));
    if !decode_query(path).is_some_and(|path| visible_location(&path)) {
        return (HIDDEN.to_owned(), false);
    }
    match query {
        None => (path.to_owned(), true),
        Some(query) => match query_preview(query) {
            Some(preview) => (format!("{path}?{preview}"), true),
            None => (format!("{path}?{HIDDEN}"), false),
        },
    }
}

fn visible_location(value: &str) -> bool {
    !text::ambiguous(value) && !value.chars().any(char::is_control)
}

fn query_preview(query: &str) -> Option<String> {
    let mut preview = String::with_capacity(query.len());
    for (index, pair) in query.split('&').enumerate() {
        if index > 0 {
            preview.push('&');
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let decoded_name = decode_query(name)?;
        let decoded_value = decode_query(value)?;
        let secret = key::secret(&decoded_name);
        if !visible_location(&decoded_name) || (!secret && !visible_location(&decoded_value)) {
            return None;
        }
        preview.push_str(name);
        if pair.contains('=') {
            preview.push('=');
            preview.push_str(if secret { HIDDEN } else { value });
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

pub(super) fn body(method: &str, target: &str, bytes: &[u8]) -> (Option<String>, Completeness) {
    use Completeness::{Complete, Incomplete};
    let route = target.split_once('?').map_or(target, |(path, _)| path);
    if (method, route) == ("PUT", "/api/v1/files/text") {
        return match std::str::from_utf8(bytes) {
            Ok(source) if !text::has_controls(source) => (
                (!source.is_empty()).then(|| text::mask(source).into_owned()),
                Complete,
            ),
            _ => (Some(HIDDEN.to_owned()), Incomplete),
        };
    }
    if matches!(
        (method, route),
        ("POST", "/api/v1/files/upload") | ("PUT", "/api/v1/settings/wallpaper")
    ) || (method == "PATCH" && route.starts_with("/api/v1/files/uploads/"))
    {
        let size = bytes.len();
        let unit = if size == 1 { "byte" } else { "bytes" };
        return (Some(format!("{HIDDEN} ({size} {unit})")), Complete);
    }
    if bytes.is_empty() {
        return (None, Complete);
    }
    let (preview, completeness) = json::preview(route, bytes);
    (Some(preview), completeness)
}

#[cfg(test)]
mod tests;
