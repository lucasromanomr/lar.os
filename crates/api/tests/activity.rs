#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::routing::{get, post};
use http_body_util::BodyExt;
use lar_api::activity::{self, ActivityState};
use lar_application::activity::{ListActivity, RecordChange};
use lar_domain::DomainError;
use lar_domain::activity::{ActivityStore, Change, NewChange};
use lar_domain::auth::{Clock, Role, User, Username};
use tower::ServiceExt;

#[derive(Default)]
struct Store(Mutex<Vec<Change>>);

#[async_trait]
impl ActivityStore for Store {
    async fn add(&self, change: &NewChange, at: SystemTime) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let id = all.len() as i64 + 1;
        all.push(Change {
            id,
            at,
            change: change.clone(),
        });
        Ok(())
    }
    async fn list(&self, before: Option<i64>, limit: u32) -> Result<Vec<Change>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all
            .iter()
            .rev()
            .filter(|c| c.id < before.unwrap_or(i64::MAX))
            .take(limit as usize)
            .cloned()
            .collect())
    }
}

struct Epoch;

impl Clock for Epoch {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

async fn signed_in(mut req: Request, next: Next) -> axum::response::Response {
    let user = User {
        id: 1,
        username: Username::parse("lucas").unwrap(),
        role: Role::Admin,
    };
    req.extensions_mut().insert(user);
    next.run(req).await
}

fn app(store: Arc<Store>) -> Router {
    let state = ActivityState {
        list: ListActivity::new(store.clone()),
        record: RecordChange::new(store, Arc::new(Epoch)),
    };
    let routes = Router::new()
        .route(
            "/api/v1/apps/immich/restart",
            post(|| async { StatusCode::NO_CONTENT }),
        )
        .route(
            "/api/v1/apps/broken/restart",
            post(|| async { StatusCode::CONFLICT }),
        )
        .route("/api/v1/desktop/icons", post(|| async { StatusCode::OK }))
        .route("/api/v1/apps", get(|| async { "[]" }))
        .nest("/api/v1/activity", activity::routes(state.clone()));
    activity::record_changes(routes, state).route_layer(middleware::from_fn(signed_in))
}

async fn send(app: &Router, method: &str, uri: &str) -> (StatusCode, serde_json::Value) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn records_successful_writes_only() {
    let store = Arc::new(Store::default());
    let app = app(store.clone());
    send(&app, "POST", "/api/v1/apps/immich/restart?x=secret").await;
    send(&app, "POST", "/api/v1/apps/broken/restart").await;
    send(&app, "POST", "/api/v1/desktop/icons").await;
    send(&app, "GET", "/api/v1/apps").await;
    // The record is written on a task of its own.
    for _ in 0..50 {
        if !store.0.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    let (status, page) = send(&app, "GET", "/api/v1/activity?limit=10").await;
    assert_eq!(status, StatusCode::OK);
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["user"], "lucas");
    assert_eq!(items[0]["path"], "/api/v1/apps/immich/restart");
    assert_eq!(items[0]["status"], 204);
    assert_eq!(items[0]["at"], "1970-01-01T00:00:00Z");
    assert!(page["next"].is_null());
}

#[tokio::test]
async fn bad_paging_numbers_are_rejected() {
    let (status, body) = send(&app(Arc::default()), "GET", "/api/v1/activity?before=abc").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "invalid");
}
