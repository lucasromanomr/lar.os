//! Public capabilities grant one operation and never include folder details.
#![allow(clippy::unwrap_used)]
use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use lar_api::file_requests::{self, FileRequestsState};
use lar_domain::{
    DomainError,
    auth::{Clock, SessionToken, TokenSource},
    file_requests::{FileRequest, Limits, RequestStore, missing},
    files::{ByteStream, FileName},
    notifications::{NewNotification, Notifier},
    share_links::ShareToken,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tower::ServiceExt;

#[derive(Default)]
struct Fake {
    current: Mutex<Option<(ShareToken, FileRequest)>>,
    notices: Mutex<Vec<NewNotification>>,
}

impl Clock for Fake {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1000)
    }
}

impl TokenSource for Fake {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([1; 32]))
    }
}

#[async_trait]
impl Notifier for Fake {
    async fn notify(&self, n: NewNotification) {
        self.notices.lock().unwrap().push(n)
    }
}

#[async_trait]
impl RequestStore for Fake {
    async fn create(
        &self,
        token: &ShareToken,
        l: Limits,
        expires_at: i64,
    ) -> Result<FileRequest, DomainError> {
        let r = FileRequest {
            id: 1,
            folder: FileName::parse("Inbox")?,
            identity: "private".into(),
            expires_at,
            total: l.total,
            per_file: l.per_file,
            used: 0,
            received: 0,
        };
        *self.current.lock().unwrap() = Some((token.clone(), r.clone()));
        Ok(r)
    }
    async fn list(&self) -> Result<Vec<FileRequest>, DomainError> {
        Ok(self
            .current
            .lock()
            .unwrap()
            .iter()
            .map(|(_, r)| r.clone())
            .collect())
    }
    async fn find(&self, token: &ShareToken) -> Result<FileRequest, DomainError> {
        self.current
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(t, _)| t == token)
            .map(|(_, r)| r.clone())
            .ok_or_else(missing)
    }
    async fn revoke(&self, _: i64) -> Result<(), DomainError> {
        *self.current.lock().unwrap() = None;
        Ok(())
    }
    async fn deliver(
        &self,
        _: &FileRequest,
        _: FileName,
        size: i64,
        _: ByteStream,
    ) -> Result<(), DomainError> {
        let mut current = self.current.lock().unwrap();
        let r = &mut current.as_mut().unwrap().1;
        r.used += size;
        r.received += 1;
        Ok(())
    }
}

async fn call(app: &Router, method: &str, url: &str, token: &str, body: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(url)
        .header("content-type", "application/json")
        .header("x-request-token", token)
        .header("x-file-name", "eC50eHQ")
        .header("content-length", body.len())
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn file_requests_separate_owner_and_guest_and_notify_without_a_file_name() {
    let fake = Arc::new(Fake::default());
    let state = FileRequestsState::new(fake.clone(), fake.clone(), fake.clone(), fake.clone());
    let app = Router::new()
        .nest("/owner", file_requests::routes(state.clone()))
        .nest("/guest", file_requests::public_routes(state));
    let (status, created) = call(
        &app,
        "POST",
        "/owner",
        "",
        r#"{"lifetime":60,"total":8,"perFile":5}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let token = created["urlPath"]
        .as_str()
        .unwrap()
        .strip_prefix("/request#")
        .unwrap();
    assert_eq!(token.len(), 43);
    let (_, list) = call(&app, "GET", "/owner", "", "").await;
    assert_eq!(list[0]["folder"], "Inbox");
    assert!(!list.to_string().contains(token));
    let (_, info) = call(&app, "GET", "/guest", token, "").await;
    assert_eq!(info, json!({"perFile":5,"expiresAt":1060}));
    for path in ["/guest/list", "/guest/download", "/guest/1"] {
        assert_eq!(call(&app, "GET", path, token, "").await.0, StatusCode::NOT_FOUND);
    }
    assert_eq!(
        call(&app, "POST", "/guest", "bogus", "x").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&app, "POST", "/guest", token, "123456").await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&app, "POST", "/guest", token, "12345").await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "POST", "/guest", token, "abcd").await.0,
        StatusCode::CONFLICT
    );
    let notices = fake.notices.lock().unwrap().clone();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].code, "file_request_received");
    assert!(!notices[0].message.contains("x.txt"));
    assert_eq!(
        call(&app, "DELETE", "/owner/1", "", "").await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "POST", "/guest", token, "xx").await.0,
        StatusCode::NOT_FOUND
    );
}
