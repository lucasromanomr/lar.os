//! Exercises the journal adapter with real tracing output and plain service messages.

use lar_domain::system::JournalPriority::{self, Error, Info, Warning};
use serde_json::json;

use crate::system::journal_json::parse_entry;

fn assert_event(raw: &str, message: &str, level: JournalPriority, target: &str, fields: &[(&str, &str)]) {
    let line = json!({
        "__REALTIME_TIMESTAMP": "1765411200000000",
        "PRIORITY": "6", "SYSLOG_IDENTIFIER": "lar", "MESSAGE": raw,
    });
    let entry = parse_entry(&line.to_string()).unwrap();
    assert_eq!(entry.priority, level);
    assert_eq!(entry.message, message);
    assert_eq!(entry.target.as_deref(), Some(target));
    let fields_read: Vec<_> = entry
        .fields
        .iter()
        .map(|f| (f.key.as_str(), f.value.as_str()))
        .collect();
    assert_eq!(fields_read, fields);
}

#[test]
fn parses_the_pi_tracing_lines() {
    assert_event(
        "\x1b[2m2026-12-11T12:00:30.377169Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlar::store_wiring\x1b[0m\x1b[2m:\x1b[0m app catalog refreshed \x1b[3mchanged\x1b[0m\x1b[2m=\x1b[0mfalse \x1b[3mapps\x1b[0m\x1b[2m=\x1b[0m266",
        "app catalog refreshed",
        Info,
        "lar::store_wiring",
        &[("changed", "false"), ("apps", "266")],
    );
    assert_event(
        "\x1b[2m2026-12-11T12:49:38.277856Z\x1b[0m \x1b[33m WARN\x1b[0m \x1b[2mlar_application::updates::check_for_updates\x1b[0m\x1b[2m:\x1b[0m update check failed \x1b[3merror\x1b[0m\x1b[2m=\x1b[0mgithub failed: GitHub answered 403 Forbidden",
        "update check failed",
        Warning,
        "lar_application::updates::check_for_updates",
        &[("error", "github failed: GitHub answered 403 Forbidden")],
    );
    assert_event(
        "\x1b[2m2026-12-11T12:49:38.277939Z\x1b[0m \x1b[31mERROR\x1b[0m \x1b[2mtower_http::trace::on_failure\x1b[0m\x1b[2m:\x1b[0m response failed \x1b[3mclassification\x1b[0m\x1b[2m=\x1b[0mStatus code: 503 Service Unavailable \x1b[3mlatency\x1b[0m\x1b[2m=\x1b[0m64 ms",
        "response failed",
        Error,
        "tower_http::trace::on_failure",
        &[
            ("classification", "Status code: 503 Service Unavailable"),
            ("latency", "64 ms"),
        ],
    );
    assert_event(
        "\x1b[2m2026-12-11T12:00:28.667088Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlar_infrastructure::power::meter_probe\x1b[0m\x1b[2m:\x1b[0m power meter chosen \x1b[3msource\x1b[0m\x1b[2m=\x1b[0m\"piPmic\"",
        "power meter chosen",
        Info,
        "lar_infrastructure::power::meter_probe",
        &[("source", "piPmic")],
    );
}

#[test]
fn parses_unstyled_fields_and_keeps_spaces_and_escaped_quotes() {
    assert_event(
        " WARN lar_application::updates::check_for_updates: update check failed error=github failed: GitHub answered 403 Forbidden",
        "update check failed",
        Warning,
        "lar_application::updates::check_for_updates",
        &[("error", "github failed: GitHub answered 403 Forbidden")],
    );
    assert_event(
        r#"ERROR tower_http::trace::on_failure: response failed classification=Status code: 503 Service Unavailable latency=64 ms source.name="hé path=thing \"quoted\"" code=503"#,
        "response failed",
        Error,
        "tower_http::trace::on_failure",
        &[
            ("classification", "Status code: 503 Service Unavailable"),
            ("latency", "64 ms"),
            ("source.name", r#"hé path=thing "quoted""#),
            ("code", "503"),
        ],
    );
    assert_event(
        "TRACE lar::probe: value",
        "value",
        JournalPriority::Debug,
        "lar::probe",
        &[],
    );
}

#[test]
fn styled_boundaries_keep_key_like_text_in_a_message_and_display_value() {
    assert_event(
        " INFO lar::feed: a=b is used \x1b[3merror\x1b[0m\x1b[2m=\x1b[0mstatus: reason=unknown \x1b[3mok\x1b[0m=false",
        "a=b is used",
        Info,
        "lar::feed",
        &[("error", "status: reason=unknown"), ("ok", "false")],
    );
}

#[test]
fn keeps_plain_messages_and_cleans_controls_for_every_source() {
    for (identifier, raw, message) in [
        (
            "systemd",
            "lar.service: State 'stop-sigterm' timed out. Killing.",
            "lar.service: State 'stop-sigterm' timed out. Killing.",
        ),
        (
            "kernel",
            "\x1b[33mdevice\x1b[0m \x1b]8;;https://example.com\x07ready\x1b]8;;\x1b\\\n\x1b[0m",
            "device ready",
        ),
        (
            "lar",
            "\x1b[2mnot-a-timestamp INFO lar::x: ordinary\x1b[0m",
            "not-a-timestamp INFO lar::x: ordinary",
        ),
        (
            "systemd",
            " WARN core: left unchanged",
            " WARN core: left unchanged",
        ),
    ] {
        let line = json!({"__REALTIME_TIMESTAMP": "1", "PRIORITY": "4", "SYSLOG_IDENTIFIER": identifier, "MESSAGE": raw});
        let entry = parse_entry(&line.to_string()).unwrap();
        assert_eq!(entry.message, message);
        assert_eq!(entry.priority, Warning);
        assert!(entry.target.is_none() && entry.fields.is_empty());
    }
}
