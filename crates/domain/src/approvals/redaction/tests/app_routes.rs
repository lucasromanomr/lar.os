use super::{SAMPLE, assert_redacted};
use serde_json::json;

#[test]
fn masks_credentials_in_app_routes() {
    assert_redacted([
        (
            "/backups/plans",
            json!({"settings":{"name":"Photos"},"folder":"Backup/Photos","password":SAMPLE}),
            "/folder",
            "Backup/Photos",
        ),
        (
            "/backups/recovery/snapshots",
            json!({"folder":"Backup/Photos","password":SAMPLE}),
            "/folder",
            "Backup/Photos",
        ),
        (
            "/backups/recovery/snapshots/abc/restore",
            json!({"folder":"Backup/Photos","password":SAMPLE}),
            "/folder",
            "Backup/Photos",
        ),
        (
            "/notifications/delivery",
            json!({"smtp":{"host":"example.com","port":587,"security":"starttls","from":"mail@example.com","password":SAMPLE}}),
            "/smtp/host",
            "example.com",
        ),
        (
            "/notifications/channels",
            json!({"name":"Alerts","kind":"webhook","minLevel":"critical","url":format!("https://user:{SAMPLE}@example.com:8443/{SAMPLE}?code={SAMPLE}#{SAMPLE}")}),
            "/url",
            "https://example.com:8443/[hidden]",
        ),
        (
            "/notifications/channels",
            json!({"name":"Alerts","kind":"telegram","minLevel":"critical","botToken":SAMPLE,"chatId":"1234"}),
            "/chatId",
            "1234",
        ),
        (
            "/apps/install",
            json!({"storeId":"photos","env":[{"service":"photo","name":"COLOR","value":SAMPLE}]}),
            "/env/0/name",
            "COLOR",
        ),
        (
            "/apps/photos/settings",
            json!({"env":[{"service":"photo","name":"COLOR","value":SAMPLE}],"labels":[{"service":"photo","key":"service.auth-key","value":SAMPLE},{"service":"photo","key":"title","value":"Photos"}]}),
            "/labels/1/value",
            "Photos",
        ),
        (
            "/apps/custom/convert",
            json!({"kind":"dockerRun","command":format!("docker run -e COLOR={SAMPLE} photos")}),
            "/kind",
            "dockerRun",
        ),
        (
            "/apps/custom/convert",
            json!({"kind":"form","form":{"image":"photos","env":[{"name":"COLOR","value":SAMPLE}]}}),
            "/form/image",
            "photos",
        ),
        (
            "/apps/custom/convert",
            json!({"kind":"url","url":format!("https://example.com/compose.yml?signature={SAMPLE}")}),
            "/url",
            "https://example.com/compose.yml?[hidden]",
        ),
        (
            "/links",
            json!({"title":"Photos","url":format!("https://u:{SAMPLE}@example.com/photos?a={SAMPLE}#{SAMPLE}"),"iconUrl":format!("https://example.com/icon.png?x={SAMPLE}")}),
            "/url",
            "https://[hidden]@example.com/photos?[hidden]#[hidden]",
        ),
        (
            "/links/1",
            json!({"title":"Photos","url":format!("https://example.com/photos?x={SAMPLE}")}),
            "/title",
            "Photos",
        ),
        (
            "/store/sources",
            json!({"name":"Media","url":format!("https://example.com/store.zip?signature={SAMPLE}")}),
            "/url",
            "https://example.com/store.zip?[hidden]",
        ),
        (
            "/gateway/routes",
            json!({"hostname":"example.com","target":format!("http://example.com:8090/?sig={SAMPLE}")}),
            "/hostname",
            "example.com",
        ),
    ]);
}

#[test]
fn url_fields_without_credentials_remain_visible_and_reviewable() {
    for icon in [
        json!(null),
        json!(""),
        json!("/icons/photo.png"),
        json!("data:image/png;base64,aGVsbG8="),
        json!("https://example.com/icons/photo.png"),
    ] {
        assert_url_field("/apps/photos/settings", "iconUrl", &icon, &icon);
        assert_url_field("/links", "iconUrl", &icon, &icon);
    }
    assert_url_field(
        "/apps/photos/settings",
        "iconUrl",
        &json!("/icons/photo.png?token=fixture#fragment"),
        &json!("/icons/photo.png?[hidden]#[hidden]"),
    );
    assert_url_field(
        "/apps/photos/settings",
        "iconUrl",
        &json!("https://ex%61mple.com/photo.png?signature=fixture"),
        &json!("https://ex%61mple.com/photo.png?[hidden]"),
    );
    for target in ["http://127.0.0.1:8080", "127.0.0.1:8080", "http://fd00::1:8080"] {
        assert_url_field("/gateway/routes", "target", &json!(target), &json!(target));
    }
    assert_url_field(
        "/links",
        "url",
        &json!(" https://example.com/ "),
        &json!(" https://example.com/ "),
    );
    assert_url_field(
        "/ddns",
        "secret",
        &json!("https://example.com/update/{ip}"),
        &json!("[hidden]"),
    );
    assert_url_field("/ddns", "secret", &json!(""), &json!(""));
}

#[test]
fn an_unreadable_url_keeps_the_masked_text_for_non_sensitive_approvals() {
    let action = super::held("/links", json!({"url": "https://bad host/path?token=fixture"}));
    assert!(action.is_previewable(false));
    assert!(!action.is_previewable(true));
    let preview: serde_json::Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
    assert_eq!(preview["url"], "https://bad host/path?token=[hidden]");
}

fn assert_url_field(route: &str, field: &str, input: &serde_json::Value, expected: &serde_json::Value) {
    let action = super::held(route, json!({(field): input}));
    assert!(action.is_previewable(true), "{route}: {input}");
    let preview: serde_json::Value = serde_json::from_str(action.body.as_deref().unwrap()).unwrap();
    assert_eq!(&preview[field], expected, "{route}: {input}");
}
