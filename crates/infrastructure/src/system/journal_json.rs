//! Reads one line of `journalctl --output=json` into a journal entry.

use std::time::{Duration, UNIX_EPOCH};

use lar_domain::system::{JournalEntry, JournalPriority};
use serde_json::Value;

use super::{journal_ansi, tracing_line};

/// The entry on one JSON line, or `None` when the line is not a journal entry.
pub fn parse_entry(line: &str) -> Option<JournalEntry> {
    let value: Value = serde_json::from_str(line).ok()?;
    let micros: u64 = text(&value, "__REALTIME_TIMESTAMP")?.parse().ok()?;
    let priority = text(&value, "PRIORITY")
        .and_then(|p| p.parse().ok())
        .map_or(JournalPriority::Info, JournalPriority::from_syslog);
    let identifier = text(&value, "SYSLOG_IDENTIFIER")
        .or_else(|| text(&value, "_COMM"))
        .unwrap_or_default();
    let raw = message(value.get("MESSAGE")?)?;
    let (mut message, marked_keys) = journal_ansi::strip(&raw);
    message.truncate(message.trim_end_matches(['\n', '\r']).len());
    let styled = !marked_keys.is_empty() || raw.contains('\x1b');
    let parsed = (identifier == "lar")
        .then(|| tracing_line::parse(&message, styled.then_some(marked_keys.as_slice())))
        .flatten();
    let (priority, target, message, fields) = match parsed {
        Some(event) => (
            event.priority,
            Some(event.target.to_owned()),
            event.message.to_owned(),
            event.fields,
        ),
        None => (priority, None, message, Vec::new()),
    };
    Some(JournalEntry {
        at: UNIX_EPOCH + Duration::from_micros(micros),
        priority,
        identifier,
        message,
        target,
        fields,
    })
}

fn text(value: &Value, field: &str) -> Option<String> {
    value.get(field)?.as_str().map(str::to_owned)
}

/// journald sends a message that is not valid UTF-8 as an array of byte values.
fn message(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Array(bytes) => {
            let bytes: Option<Vec<u8>> = bytes
                .iter()
                .map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok()))
                .collect();
            Some(String::from_utf8_lossy(&bytes?).into_owned())
        }
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_service_line() {
        let e = parse_entry(r#"{"__REALTIME_TIMESTAMP":"1765411200000000","PRIORITY":"4","SYSLOG_IDENTIFIER":"lar","MESSAGE":"disk almost full\n"}"#).unwrap();
        assert_eq!(e.at, UNIX_EPOCH + Duration::from_secs(1_765_411_200));
        assert_eq!(e.priority, JournalPriority::Warning);
        assert_eq!(
            (e.identifier.as_str(), e.message.as_str()),
            ("lar", "disk almost full")
        );
    }

    #[test]
    fn a_coloured_tracing_line_without_fields_is_parsed() {
        let line = r#"{"__REALTIME_TIMESTAMP":"1","PRIORITY":"6","SYSLOG_IDENTIFIER":"lar","MESSAGE":"\u001b[2m2026-12-11T12:00:28.637267Z\u001b[0m \u001b[33m WARN\u001b[0m \u001b[2mlar::network_watch\u001b[0m\u001b[2m:\u001b[0m network: signal stream ended=soon"}"#;
        let e = parse_entry(line).unwrap();
        assert_eq!(e.priority, JournalPriority::Warning);
        assert_eq!(e.target.as_deref(), Some("lar::network_watch"));
        assert_eq!(e.message, "network: signal stream ended=soon");
        assert!(e.fields.is_empty());
    }

    #[test]
    fn falls_back_to_the_command_name_and_info() {
        let e = parse_entry(r#"{"__REALTIME_TIMESTAMP":"1","_COMM":"sshd","MESSAGE":"hi"}"#).unwrap();
        assert_eq!(
            (e.identifier.as_str(), e.priority),
            ("sshd", JournalPriority::Info)
        );
    }

    #[test]
    fn decodes_byte_array_messages() {
        let e = parse_entry(r#"{"__REALTIME_TIMESTAMP":"1","MESSAGE":[104,105,255]}"#).unwrap();
        assert_eq!(e.message, "hi\u{fffd}");
    }

    #[test]
    fn skips_lines_that_are_not_entries() {
        for line in [
            "",
            "not json",
            r#"{"MESSAGE":"no time"}"#,
            r#"{"__REALTIME_TIMESTAMP":"1","MESSAGE":null}"#,
        ] {
            assert!(parse_entry(line).is_none(), "{line}");
        }
    }
}
