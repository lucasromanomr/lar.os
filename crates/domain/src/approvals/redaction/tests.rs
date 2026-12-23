use serde_json::{Value, json};

use crate::approvals::HeldAction;

use super::HIDDEN;

const SAMPLE: &str = "approval-redaction-fixture";

mod app_routes;
mod connection_routes;

fn assert_redacted<const N: usize>(cases: [(&str, Value, &str, &str); N]) {
    for (route, input, field, expected) in cases {
        let action = held(route, input);
        let preview: Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
        assert_eq!(preview.pointer(field), Some(&json!(expected)), "{route}");
        assert!(!format!("{action:?}").contains(SAMPLE), "{route}");
    }
}

#[test]
fn masks_secret_words_without_hiding_similar_keys() {
    let hidden = [
        "clientSecret",
        "auth_key",
        "newPassword",
        "botToken",
        "privateKey",
        "presharedKey",
        "passphrase",
        "psk",
        "PIN",
        "credential",
        "apiKey",
        "recoveryCode",
        "otp",
        "APIKey",
        "CLIENT_SECRET",
        "APIKEY",
        "pReSharedKey",
        "pAsSwOrD",
        "AUTH_kEy",
        "toKen",
        "pass",
        "passcode",
        "JWT",
        "sessionCookie",
        "webhook",
    ];
    let kept = [
        "pinned",
        "keyboard",
        "monkey",
        "publicKey",
        "tokenId",
        "TOKEN_ID",
        "key",
        "bypass",
        "passive",
        "passthrough",
        "compass",
    ];
    let action = held(
        "/settings",
        json!({
            "nested": [hidden.iter().chain(&kept).map(|name| ((*name).to_owned(), json!(123))).collect::<serde_json::Map<_, _>>()],
            "items": [{"password":null,"secret":false,"otp":{"nested":SAMPLE},"credentials":[SAMPLE]}],
            "opaque": format!("smb://user:{SAMPLE}@example.com:445/share?ticket={SAMPLE}#{SAMPLE}"),
            "pairs": [{"name":"client-secret","value":SAMPLE},{"key":"pin","value":SAMPLE},{"key":"pinned","value":"keep"}]
        }),
    );
    let view: Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
    for name in hidden {
        assert_eq!(view["nested"][0][name], HIDDEN, "{name}");
    }
    for name in kept {
        assert_eq!(view["nested"][0][name], 123, "{name}");
    }
    assert_eq!(
        view["items"],
        json!([{"password":null,"secret":false,"otp":HIDDEN,"credentials":HIDDEN}])
    );
    assert_eq!(view["opaque"], "smb://example.com:445/share");
    assert_eq!(
        view["pairs"],
        json!([{"name":"client-secret","value":HIDDEN},{"key":"pin","value":HIDDEN},{"key":"pinned","value":"keep"}])
    );
    assert!(!format!("{action:?}").contains(SAMPLE));
}

#[test]
fn keeps_original_query_spelling_except_for_secret_values() {
    let target = format!(
        "/api/v1/apps/photo?deleteData=true&%41PI%2dKEY={SAMPLE}&auth+Key={SAMPLE}&tOkEnId=abc%26def&flag&empty=&path=My+Files"
    );
    let action = HeldAction::new("DELETE", &target, b"");
    assert_eq!(
        action.path,
        "/api/v1/apps/photo?deleteData=true&%41PI%2dKEY=[hidden]&auth+Key=[hidden]&tOkEnId=abc%26def&flag&empty=&path=My+Files"
    );
    assert_eq!(action.body, None);
    for query in [
        "token=%XX&ok=true",
        "pin=invalid%",
        "name=%FF",
        "%C3=x",
        "name=#fragment",
    ] {
        let target = format!("/api/v1/apps/photo?{query}");
        assert_eq!(
            HeldAction::new("DELETE", &target, b"").path,
            "/api/v1/apps/photo?[hidden]"
        );
    }
}

#[test]
fn hides_opaque_or_deep_bodies_whole_and_keeps_the_editor_path() {
    let deep = format!("{}\"{SAMPLE}\"{}", "[".repeat(150), "]".repeat(150));
    for bytes in [
        b"{invalid".as_slice(),
        SAMPLE.as_bytes(),
        br#""opaque-body-fixture""#,
        &[0xff, 0x00],
        deep.as_bytes(),
    ] {
        let action = HeldAction::new("PATCH", "/api/v1/links/1", bytes);
        assert_eq!(action.body.as_deref(), Some(HIDDEN));
    }
    let bytes = serde_json::to_vec(&json!({"note":SAMPLE})).unwrap();
    for path in [
        "/files/text?path=Notes%2Fexample.json",
        "/files/upload?name=example.json",
        "/files/uploads/1?offset=0",
        "/settings/wallpaper",
    ] {
        let target = format!("/api/v1{path}");
        let action = HeldAction::new("PUT", &target, &bytes);
        assert_eq!(action.path, target);
        assert_eq!(action.body.as_deref(), Some(HIDDEN));
    }
}

#[test]
fn compose_preserves_risk_lines_and_masks_both_environment_forms() {
    let yaml = format!(
        "services:\n  café:\n    image: example.com/cafe:v1\n    privileged: true\n    network_mode: host\n    volumes: [./data:/data]\n    ports: [\"8080:80\"]\n    environment:\n      COLOR: {SAMPLE}\n      EMPTY:\n    labels:\n      private-key: \"{SAMPLE}\"\n      site: https://user:{SAMPLE}@example.com/images?password={SAMPLE}\n  worker:\n    image: example.com/worker:v1\n    environment:\n    - MODE={SAMPLE}\n    - 'STYLE={SAMPLE}' # {SAMPLE}\n    - INHERITED\n"
    );
    for (route, field) in [
        ("/apps/custom", "compose"),
        ("/apps/photos/compose", "yaml"),
        ("/apps/photos/compose/check", "yaml"),
        ("/apps/custom/convert", "compose"),
    ] {
        let action = held(
            route,
            json!({"id":"photos","name":"Photos","kind":"compose",field:yaml}),
        );
        assert!(!format!("{action:?}").contains(SAMPLE), "{route}");
        let view: Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
        let preview = view[field].as_str().unwrap();
        for line in [
            "image: example.com/cafe:v1",
            "privileged: true",
            "network_mode: host",
            "volumes: [./data:/data]",
            "ports: [\"8080:80\"]",
            "COLOR: \"[hidden]\"",
            "MODE=[hidden]",
            "STYLE=[hidden]",
            "INHERITED",
            "private-key: \"[hidden]\"",
            "https://example.com/images",
        ] {
            assert!(preview.contains(line), "{route}: {line}");
        }
    }
}

#[test]
fn compose_masks_command_and_secret_lists_without_losing_runtime_details() {
    let yaml = format!(
        r#"services:
  web:
    image: example.com/web:v1
    privileged: true
    volumes: [./data:/data]
    ports: ["8080:80"]
    command:
      - serve
      - --pass={SAMPLE}
    healthcheck:
      test: ["CMD", "check", "--token={SAMPLE}"]
  worker:
    image: example.com/worker:v1
    entrypoint: ["worker", "--cookie={SAMPLE}"]
    healthcheck: {{test: ["CMD", "--jwt={SAMPLE}"], interval: 30s}}
    x-passwords:
      - {SAMPLE}
    x-tokens: [{SAMPLE}]
"#
    );
    let action = held("/apps/custom", json!({"compose":yaml}));
    let view: Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
    let preview = view["compose"].as_str().unwrap();
    assert!(!preview.contains(SAMPLE));
    for part in [
        "image: example.com/web:v1",
        "image: example.com/worker:v1",
        "privileged: true",
        "volumes: [./data:/data]",
        "ports: [\"8080:80\"]",
        "command:\n      - \"[hidden]\"\n      - \"[hidden]\"",
        "test: \"[hidden]\"",
        "entrypoint: \"[hidden]\"",
        "healthcheck: {test: \"[hidden]\", interval: 30s}",
        "x-passwords:\n      - \"[hidden]\"",
        "x-tokens: \"[hidden]\"",
    ] {
        assert!(preview.contains(part), "missing {part}");
    }
}

#[test]
fn compose_hides_ambiguous_credentials_whole() {
    for yaml in [
        format!("services: {{photo: {{password: {SAMPLE}}}}}"),
        format!("services:\n  photo:\n    password: |\n      {SAMPLE}"),
        format!("services:\n  photo:\n    password: &anchor {SAMPLE}"),
        format!("services:\n  photo:\n    command: &anchor [{SAMPLE}]"),
        format!("services:\n  photo:\n    command: ['{SAMPLE}',\n      other]"),
        format!("services:\n  photo:\n    command:\n      - |\n        {SAMPLE}"),
        format!("services:\n  photo:\n    command: [!!str {SAMPLE}]"),
        format!("services:\n  photo:\n    command: [*undefined, {SAMPLE}]"),
        format!("services:\n  photo:\n    password: \"{SAMPLE}\n      and more\""),
        format!("services:\n  photo:\n    password:\n      {SAMPLE}"),
        format!("services:\n  photo:\n    environment: [{SAMPLE}, COLOR={SAMPLE}]"),
        "services:\n  photo:\n    environment: opaqueFixture".to_owned(),
        format!("services: {{}}\nconfigs:\n  runtime:\n    content: {SAMPLE}"),
        format!("services: {{}}\nsecrets:\n  runtime:\n    content: {SAMPLE}"),
        format!("services: {{bad: {SAMPLE}"),
    ] {
        let action = held("/apps/custom", json!({"name":"Photos","compose":yaml}));
        let view: Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
        assert_eq!(view, json!({"name":"Photos","compose":HIDDEN}));
    }
}

#[test]
fn non_secret_request_fields_survive_the_preview() {
    for (route, input) in [
        ("/backups/plans/1/replica", json!({"driveId":2,"keepLast":3})),
        (
            "/automations",
            json!({"name":"Photo backup","trigger":{"kind":"every","hours":6},"action":{"kind":"restart","app":"photos"}}),
        ),
        (
            "/vms",
            json!({"name":"Lab","vcpus":2,"memoryMib":2048,"diskGib":32,"source":{"kind":"iso","path":"install.iso"},"network":"private"}),
        ),
        ("/ups/settings", json!({"shutdown":true,"shutdownAt":20})),
        (
            "/settings",
            json!({"updateChannel":"stable","autoInstallUpdates":true}),
        ),
    ] {
        let action = held(route, input.clone());
        let preview: Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
        assert_eq!(preview, input, "{route}");
    }
}

fn held(route: &str, input: Value) -> HeldAction {
    HeldAction::new(
        "POST",
        &format!("/api/v1{route}"),
        &serde_json::to_vec(&input).unwrap(),
    )
}
