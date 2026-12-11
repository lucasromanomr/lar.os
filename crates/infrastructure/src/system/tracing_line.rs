//! Decodes the human-readable tracing formatter used by the server.

use lar_domain::system::{JournalPriority, LogField};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::journal_ansi::{key_len, strip};

pub(super) struct Event<'a> {
    pub priority: JournalPriority,
    pub target: &'a str,
    pub message: &'a str,
    pub fields: Vec<LogField>,
}

/// Reads the tracing prefix and splits the event into its message and fields.
pub(super) fn parse<'a>(line: &'a str, keys: Option<&[usize]>) -> Option<Event<'a>> {
    let rest = line.trim_start();
    let (first, rest) = rest.split_once(' ')?;
    let (level, rest) = if OffsetDateTime::parse(first, &Rfc3339).is_ok() {
        rest.trim_start().split_once(' ')?
    } else {
        (first, rest)
    };
    let priority = match level {
        "ERROR" => JournalPriority::Error,
        "WARN" => JournalPriority::Warning,
        "INFO" => JournalPriority::Info,
        "DEBUG" | "TRACE" => JournalPriority::Debug,
        _ => return None,
    };
    let rest = rest.trim_start();
    let (target, body) = rest
        .split_once(": ")
        .or_else(|| rest.strip_suffix(':').map(|t| (t, "")))?;
    if target.is_empty()
        || !target.split("::").all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        })
    {
        return None;
    }
    let base = line.len() - body.len();
    let offsets = match keys {
        Some(keys) => keys
            .iter()
            .filter_map(|at| at.checked_sub(base))
            .filter(|&at| boundary(body, at).is_some())
            .collect(),
        None => plain_keys(body),
    };
    let message = body[..offsets.first().copied().unwrap_or(body.len())].trim_end();
    let fields = offsets
        .iter()
        .copied()
        .zip(offsets.iter().copied().skip(1).chain([body.len()]))
        .filter_map(|(at, end)| {
            let (key, value) = body[at..end].split_once('=')?;
            Some(LogField {
                key: key.to_owned(),
                value: strip(&decode(value.trim_end())).0,
            })
        })
        .collect();
    Some(Event {
        priority,
        target,
        message,
        fields,
    })
}

fn boundary(body: &str, at: usize) -> Option<&str> {
    if at > 0 && !body.as_bytes()[at - 1].is_ascii_whitespace() {
        return None;
    }
    let rest = body.get(at..)?;
    let len = key_len(rest);
    (len > 0 && rest.as_bytes().get(len) == Some(&b'=')).then(|| &rest[len + 1..])
}

fn plain_keys(body: &str) -> Vec<usize> {
    let mut keys = Vec::new();
    let mut skip_until = 0;
    for (at, _) in body.char_indices() {
        if at >= skip_until
            && let Some(value) = boundary(body, at)
        {
            keys.push(at);
            if let Some(quoted) = value.strip_prefix('"')
                && let Some(close) = closing_quote(quoted)
            {
                skip_until = body.len() - quoted.len() + close + 1;
            }
        }
    }
    keys
}

fn closing_quote(inner: &str) -> Option<usize> {
    let mut escaped = false;
    for (at, c) in inner.char_indices() {
        if c == '"' && !escaped {
            return Some(at);
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

fn decode(value: &str) -> String {
    if let Ok(decoded) = serde_json::from_str::<String>(value) {
        return decoded;
    }
    let Some(inner) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return value.to_owned();
    };
    if closing_quote(&value[1..]) != Some(inner.len()) {
        return value.to_owned();
    }
    let mut text = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        let Some(escape) = chars.next() else {
            return value.to_owned();
        };
        text.push(match escape {
            '0' => '\0',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '"' | '\\' => escape,
            'u' => {
                let Some(rest) = chars.as_str().strip_prefix('{') else {
                    return value.to_owned();
                };
                let Some((hex, rest)) = rest.split_once('}') else {
                    return value.to_owned();
                };
                let Some(c) = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) else {
                    return value.to_owned();
                };
                chars = rest.chars();
                c
            }
            _ => return value.to_owned(),
        });
    }
    text
}

#[cfg(test)]
#[path = "tracing_line_tests.rs"]
mod tests;
