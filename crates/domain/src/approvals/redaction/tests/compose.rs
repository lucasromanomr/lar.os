use super::{HIDDEN, SAMPLE, held};
use serde_json::{Value, json};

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
        assert!(action.is_previewable(true), "{route}");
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
            "https://[hidden]@example.com/images?[hidden]",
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
        "command:\n      - serve\n      - \"--pass=[hidden]\"",
        "test: [\"CMD\", \"check\", \"--token=[hidden]\"]",
        "entrypoint: [\"worker\", \"--cookie=[hidden]\"]",
        "healthcheck: {test: [\"CMD\", \"--jwt=[hidden]\"], interval: 30s}",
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
        assert!(!action.is_previewable(false));
    }
}

#[test]
fn missing_decision_fields_cannot_be_disguised_as_masks() {
    for snippet in [
        "    image: '[hidden]'",
        "    privileged: '[hidden]'",
        "    network_mode: '[hidden]'",
        "    pid: '[hidden]'",
        "    cap_add: ['[hidden]']",
        "    devices: ['[hidden]']",
        "    volumes: ['[hidden]']",
        "    ports: ['[hidden]']",
        "    volumes: ['https://example.com/?token=fixture']",
    ] {
        let action = held(
            "/apps/custom",
            json!({"compose":format!("services:\n  demo:\n{snippet}\n")}),
        );
        assert!(!action.is_previewable(false), "{snippet}");
    }
    for input in [
        json!({"id":HIDDEN}),
        json!({"hostPath":"https://example.com/?token=fixture"}),
    ] {
        assert!(!held("/apps/custom", input).is_previewable(false));
    }
    let source = "services:\n  demo:\n    volumes: [/://host]\nvolumes:\n  share:\n    driver_opts:\n      o: 'username=u,password=p,ro'\n";
    let action = held("/apps/custom", json!({"compose":source}));
    let body = action.body.as_deref().unwrap();
    assert!(action.is_previewable(true));
    assert!(body.contains("/://host"));
    assert!(body.contains("username=u,password=[hidden],ro"));
}
