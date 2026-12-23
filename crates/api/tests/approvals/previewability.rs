use async_trait::async_trait;
use lar_domain::approvals::{ApprovalStatus, HeldAction};
use lar_domain::notifications::{NewNotification, Notifier};
use serde_json::json;

use super::*;

pub(super) async fn must_stay_held() -> StatusCode {
    panic!("the request ran without a reviewable preview");
}

struct NoNotification;

#[async_trait]
impl Notifier for NoNotification {
    async fn notify(&self, _: NewNotification) {
        panic!("an unreviewable request sent a notification");
    }
}

struct Change {
    method: &'static str,
    target: &'static str,
    body: Vec<u8>,
}

impl Change {
    fn new(method: &'static str, target: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            method,
            target,
            body: body.into(),
        }
    }

    fn compose(source: &str) -> Self {
        Self::new(
            "PUT",
            "/api/v1/apps/photo/compose",
            json!({"yaml": source}).to_string(),
        )
    }

    fn request(&self, id: Option<&str>) -> Request<Body> {
        let mut request = Request::builder().method(self.method).uri(self.target);
        if let Some(id) = id {
            request = request.header(approvals::APPROVAL_HEADER, id);
        }
        request.body(Body::from(self.body.clone())).unwrap()
    }
}

#[tokio::test]
async fn a_missing_preview_prevents_holds_and_legacy_replays_but_simulates() {
    let service = "services:\n  photo:\n    image: example.com/photo:v1\n    privileged: true\n";
    let snippets = [
        "    container_name: &ref photo\n",
        "    container_name: *ref\n",
        "    pid: !!str host\n",
        "    content: opaque-fixture\n",
        "configs:\n  example:\n    file: ./example.txt\n",
        "secrets:\n  example:\n    external: true\n",
        "    password: |\n      opaque-fixture\n",
        "    password: \"line one\n      and two\"\n",
        "    environment: {COLOR: opaque-fixture}\n",
        "    network_mode: '[hidden]'\n",
        "    privileged: false\n",
        "    network_mode: ${NETWORK_MODE}\n",
        "include: [./extra.yaml]\n",
        "    extends: {file: ./extra.yaml, service: photo}\n",
    ];
    let mut changes: Vec<_> = snippets
        .iter()
        .map(|snippet| Change::compose(&format!("{service}{snippet}")))
        .collect();
    changes.extend([
        Change::new("PUT", "/api/v1/apps/photo/compose", r#"{"yaml":false}"#),
        Change::new("PUT", "/api/v1/apps/photo/compose", "{\"yaml\": "),
        Change::new("PUT", "/api/v1/apps/photo/compose", "plain text"),
        Change::new(
            "PUT",
            "/api/v1/apps/photo/compose",
            format!("{}0{}", "[".repeat(150), "]".repeat(150)),
        ),
        Change::new("DELETE", "/api/v1/apps/photo?deleteData=true&%ZZ", Vec::new()),
        Change::new("PUT", "/api/v1/files/text?path=photo.txt", vec![0xff]),
        Change::new(
            "POST",
            "/api/v1/store/sources",
            r#"{"name":"Photos","url":"https://bad host/private?token=fixture"}"#,
        ),
        Change::new(
            "POST",
            "/api/v1/apps/custom",
            json!({"id":"[hidden]","name":"Photos","compose":service}).to_string(),
        ),
        Change::new("PUT", "/api/v1/files/text?path=%5Bhidden%5D", b"preview".to_vec()),
        Change::new("PUT", "/api/v1/files/text?path=Notes%E2%80%AE.txt", "preview"),
    ]);
    for change in changes {
        check_rejected(change).await;
    }
}

async fn check_rejected(change: Change) {
    let mut state = state();
    let seed = state.hold.clone();
    state.hold = state.hold.with_notifier(Arc::new(NoNotification));
    let token = |options| api(&state, Some(options), Arc::new(AtomicUsize::new(0)));

    let (status, result) = send(token(ApiTokenOptions::default()), change.request(None)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", change.target);
    assert_eq!(result["code"], "approval_not_previewable", "{}", change.target);
    assert!(state.list.execute(1).await.unwrap().is_empty());

    let action = HeldAction::new(change.method, change.target, &change.body);
    let old = seed.execute(1, 7, &action).await.unwrap();
    let id = old.id.to_string();
    assert_eq!(answer(&state, &id, "approve").await, StatusCode::OK);
    let (status, result) = send(token(ApiTokenOptions::default()), change.request(Some(&id))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(result["code"], "approval_not_previewable");

    let simulation = ApiTokenOptions {
        simulate: true,
        ..Default::default()
    };
    let (status, result) = send(token(simulation), change.request(Some(&id))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["simulated"], true);
    assert!(
        result["path"].as_str().unwrap().contains("[hidden]")
            || result["body"].as_str().unwrap_or_default().contains("[hidden]")
    );
    let stored = state.list.execute(1).await.unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].status, ApprovalStatus::Approved);
}

#[tokio::test]
async fn valid_compose_text_uploads_and_converter_have_reviewable_previews() {
    let state = state();
    let options = ApiTokenOptions {
        confirm_all: true,
        ..Default::default()
    };
    let yaml = concat!(
        "services:\n  photo:\n    image: example.com/photo:v1\n    privileged: true\n",
        "    network_mode: host\n    volumes: [\"/://host\"]\n",
        "    environment:\n      PASSWORD: compose-fixture\n",
        "    command: [\"serve\", \"password=compose-fixture; echo ready\"]\n",
    );
    let cases = [
        (
            Change::compose(yaml),
            &[
                "privileged: true",
                "network_mode: host",
                "/://host",
                "password=[hidden]; echo ready",
            ][..],
        ),
        (
            Change::new("PUT", "/api/v1/files/text?path=photo.txt", "password=x; rm -rf /"),
            &["password=[hidden]; rm -rf /"][..],
        ),
        (
            Change::new("POST", "/api/v1/files/upload?name=photo", vec![0, 0xff, 2]),
            &["[hidden] (3 bytes)"][..],
        ),
        (
            Change::new("PATCH", "/api/v1/files/uploads/1?offset=0", vec![0xff, 0]),
            &["[hidden] (2 bytes)"][..],
        ),
        (
            Change::new("PUT", "/api/v1/settings/wallpaper", vec![0xff]),
            &["[hidden] (1 byte)"][..],
        ),
        (
            Change::new(
                "POST",
                "/api/v1/apps/custom/convert",
                r#"{"kind":"dockerRun","command":"docker run -e DEMO=compose-fixture photo"}"#,
            ),
            &["[hidden]"][..],
        ),
    ];
    for (change, expected) in cases {
        let token = api(&state, Some(options), Arc::new(AtomicUsize::new(0)));
        let (status, result) = send(token, change.request(None)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{}", change.target);
        assert_eq!(result["code"], "approval_pending", "{}", change.target);
        let stored = state.list.execute(1).await.unwrap();
        let body = stored[0].action.body.as_deref().unwrap();
        assert!(!body.contains("compose-fixture"));
        for &expected in expected {
            assert!(
                body.contains(expected),
                "missing {expected} for {}",
                change.target
            );
        }
    }
}

#[tokio::test]
async fn stray_approval_headers_do_not_gate_tokens_whose_changes_need_no_approval() {
    let state = state();
    let runs = Arc::new(AtomicUsize::new(0));
    let skip = ApiTokenOptions {
        skip_approval: true,
        ..Default::default()
    };
    let cases = [
        ("DELETE", "/api/v1/apps/photo?deleteData=true&%ZZ", skip),
        ("POST", "/api/v1/apps/photo/restart", ApiTokenOptions::default()),
    ];
    for (method, target, options) in cases {
        let change = Change::new(method, target, vec![0; HeldAction::MAX_BODY + 1]);
        let (status, _) = send(
            api(&state, Some(options), runs.clone()),
            change.request(Some("42")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{target}");
    }
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    assert!(state.list.execute(1).await.unwrap().is_empty());
}

#[tokio::test]
async fn confirm_all_uses_the_readable_text_when_a_non_sensitive_url_cannot_be_parsed() {
    let state = state();
    let options = ApiTokenOptions {
        confirm_all: true,
        ..Default::default()
    };
    let change = Change::new(
        "POST",
        "/api/v1/links",
        r#"{"title":"Photos","url":"https://bad host/path?token=fixture"}"#,
    );
    let (status, result) = send(
        api(&state, Some(options), Arc::new(AtomicUsize::new(0))),
        change.request(None),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(result["code"], "approval_pending");
    let stored = state.list.execute(1).await.unwrap();
    let preview: Value = serde_json::from_str(stored[0].action.body.as_deref().unwrap()).unwrap();
    assert_eq!(preview["url"], "https://bad host/path?token=[hidden]");
}
