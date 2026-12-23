use serde_json::{Value, json};

use crate::approvals::HeldAction;

use super::HIDDEN;

const SAMPLE: &str = "approval-redaction-fixture";

mod app_routes;
mod compose;
mod connection_routes;
mod quoted_text;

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
    assert_eq!(
        view["opaque"],
        "smb://[hidden]@example.com:445/share?[hidden]#[hidden]"
    );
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
        assert!(!action.is_previewable(true));
        assert!(action.is_previewable(false));
    }
    let target = "/api/v1/files/text?path=Notes%2Fexample.txt";
    let editor = HeldAction::new("PUT", target, b"password=x; rm -rf /");
    assert_eq!(editor.path, target);
    assert_eq!(editor.body.as_deref(), Some("password=[hidden]; rm -rf /"));
    assert!(editor.is_previewable(true));
    assert!(!HeldAction::new("PUT", target, &[0xff]).is_previewable(true));

    for (method, target) in [
        ("POST", "/api/v1/files/upload?name=example.json"),
        ("PATCH", "/api/v1/files/uploads/1?offset=0"),
        ("PUT", "/api/v1/settings/wallpaper"),
    ] {
        let upload = HeldAction::new(method, target, &[0x00, 0xff, 0x02]);
        assert_eq!(upload.path, target);
        assert_eq!(upload.body.as_deref(), Some("[hidden] (3 bytes)"));
        assert!(upload.is_previewable(true));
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

#[test]
fn masks_free_text_and_url_components_without_eating_the_next_operation() {
    use super::text::mask;
    assert_eq!(mask("password=x; rm -rf /"), "password=[hidden]; rm -rf /");
    assert_eq!(
        mask(r#"{"password": "value with spaces", "enabled": true}"#),
        r#"{"password": "[hidden]", "enabled": true}"#,
    );
    assert_eq!(
        mask("cookie = \"two words\"&Basic fixture | Authorization: Bearer sample"),
        "cookie = \"[hidden]\"&Basic [hidden] | Authorization: Bearer [hidden]",
    );
    assert_eq!(
        mask("o=username=u,password=p,ro; https://user:fixture@example.com/dir?q=fixture#part"),
        "o=username=u,password=[hidden],ro; https://[hidden]@example.com/dir?[hidden]#[hidden]",
    );
    assert_eq!(mask("/://host"), "/://host");
    assert_eq!(
        mask(r#"fetch "https://example.com/dir?a=p&b=q#sample"; echo ready"#),
        r#"fetch "https://example.com/dir?[hidden]#[hidden]"; echo ready"#,
    );
    assert_eq!(
        mask("https://example.com/dir#part"),
        "https://example.com/dir#[hidden]"
    );
}
