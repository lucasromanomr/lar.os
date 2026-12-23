use std::sync::Mutex;

use async_trait::async_trait;
use axum::body::Bytes;
use lar_domain::notifications::{NewNotification, Notifier};

use super::*;

const TARGET: &str = "/api/v1/links?api%4Bey=approval-query-fixture&other=keep";
const ORIGINAL: &str =
    r#"{"title": "Photos","url":"https://example.com/photos?sig=approval-body-fixture-a"}"#;
const CHANGED: &str = r#"{"title": "Photos","url":"https://example.com/photos?sig=approval-body-fixture-b"}"#;

pub(super) async fn change_link(body: Bytes) -> StatusCode {
    assert_eq!(body, ORIGINAL);
    StatusCode::NO_CONTENT
}

fn request(approval: Option<&str>, body: &'static str) -> Request<Body> {
    let mut request = Request::post(TARGET);
    if let Some(id) = approval {
        request = request.header(approvals::APPROVAL_HEADER, id);
    }
    request.body(Body::from(body)).unwrap()
}

fn assert_preview(object: &Value) {
    assert_eq!(object["path"], "/api/v1/links?api%4Bey=[hidden]&other=keep");
    let body: Value = serde_json::from_str(object["body"].as_str().unwrap()).unwrap();
    assert_eq!(body["title"], "Photos");
    assert_eq!(body["url"], "https://example.com/photos?[hidden]");
    assert!(!object.to_string().contains("approval-query-fixture"));
    assert!(!object.to_string().contains("approval-body-fixture"));
}

#[derive(Default)]
pub(super) struct Notified(pub(super) Mutex<Vec<NewNotification>>);

#[async_trait]
impl Notifier for Notified {
    async fn notify(&self, notification: NewNotification) {
        self.0.lock().unwrap().push(notification);
    }
}

struct CheckNotification;

#[async_trait]
impl Notifier for CheckNotification {
    async fn notify(&self, notification: NewNotification) {
        assert_eq!(notification.code, "agent_approval_requested");
        assert_eq!(
            notification.param("path"),
            Some("/api/v1/links?api%4Bey=[hidden]&other=keep")
        );
        let debug = format!("{notification:?}");
        assert!(!debug.contains("approval-query-fixture"));
        assert!(!debug.contains("approval-body-fixture"));
    }
}

#[tokio::test]
async fn simulation_and_list_show_only_the_redacted_preview() {
    let mut state = state();
    state.hold = state.hold.with_notifier(Arc::new(CheckNotification));
    let runs = Arc::new(AtomicUsize::new(0));
    let confirm_all = ApiTokenOptions {
        confirm_all: true,
        ..ApiTokenOptions::default()
    };
    let simulation = ApiTokenOptions {
        simulate: true,
        ..confirm_all
    };
    let (status, result) = send(
        api(&state, Some(simulation), runs.clone()),
        request(None, ORIGINAL),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["simulated"], true);
    assert_eq!(result["needsApproval"], true);
    assert_preview(&result);
    assert!(state.list.execute(1).await.unwrap().is_empty());

    let (status, pending) = send(api(&state, Some(confirm_all), runs), request(None, ORIGINAL)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(pending["code"], "approval_pending");
    let (_, listed) = send(
        owner(&state),
        Request::get(approvals::PREFIX).body(Body::empty()).unwrap(),
    )
    .await;
    assert_preview(&listed[0]);
    let stored = state.list.execute(1).await.unwrap();
    let debug = format!("{stored:?}");
    assert!(!debug.contains("approval-query-fixture"));
    assert!(!debug.contains("approval-body-fixture"));
}

#[tokio::test]
async fn replay_requires_the_original_bytes_even_when_two_previews_are_identical() {
    let state = state();
    let options = ApiTokenOptions {
        confirm_all: true,
        ..ApiTokenOptions::default()
    };
    let token = || api(&state, Some(options), Arc::new(AtomicUsize::new(0)));
    let (_, pending) = send(token(), request(None, ORIGINAL)).await;
    let id = pending["params"]["id"].as_str().unwrap();
    let (_, repeated) = send(token(), request(None, ORIGINAL)).await;
    assert_eq!(repeated["params"]["id"], id);
    assert_eq!(answer(&state, id, "approve").await, StatusCode::OK);
    let (status, changed) = send(token(), request(Some(id), CHANGED)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(changed["code"], "approval_invalid");
    assert_eq!(
        send(token(), request(Some(id), ORIGINAL)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        send(token(), request(Some(id), ORIGINAL)).await.1["code"],
        "approval_invalid"
    );
}
