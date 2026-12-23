#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[path = "approvals/previewability.rs"]
mod previewability;
#[path = "approvals/redaction.rs"]
mod redaction;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::{delete, patch, post, put};
use axum::{Extension, Router, middleware};
use http_body_util::BodyExt;
use lar_api::approvals::{self, ApprovalsState};
use lar_application::approvals::{DecideApproval, HoldAction, ListApprovals, UseApproval};
use lar_domain::DomainError;
use lar_domain::api_tokens::{ApiTokenGrant, ApiTokenOptions, ApiTokenScope};
use lar_domain::approvals::{Approval, ApprovalStatus, ApprovalStore, HeldAction, UseOutcome};
use lar_domain::auth::{Clock, Role, User, Username};
use serde_json::Value;
use tower::ServiceExt;

#[derive(Default)]
struct Memory(Mutex<Vec<Approval>>);

#[async_trait]
impl ApprovalStore for Memory {
    async fn hold(
        &self,
        user_id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<(Approval, bool), DomainError> {
        let mut all = self.0.lock().unwrap();
        let same = |a: &&Approval| {
            a.token_id == token_id
                && a.action.digest() == action.digest()
                && a.status_at(now) == ApprovalStatus::Pending
        };
        if let Some(open) = all.iter().find(same) {
            return Ok((open.clone(), false));
        }
        let approval = Approval {
            id: i64::try_from(all.len()).unwrap() + 1,
            user_id,
            token_id,
            token_name: "Claude".into(),
            action: action.clone(),
            status: ApprovalStatus::Pending,
            created_at: now,
            decided_at: None,
        };
        all.push(approval.clone());
        Ok((approval, true))
    }
    async fn use_approval(
        &self,
        id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<UseOutcome, DomainError> {
        let mut all = self.0.lock().unwrap();
        let fits =
            |a: &&mut Approval| a.id == id && a.token_id == token_id && a.action.digest() == action.digest();
        let Some(a) = all.iter_mut().find(fits) else {
            return Ok(UseOutcome::Invalid);
        };
        Ok(match a.status_at(now) {
            ApprovalStatus::Approved => {
                a.status = ApprovalStatus::Used;
                UseOutcome::Go
            }
            ApprovalStatus::Pending => UseOutcome::Pending,
            ApprovalStatus::Denied => UseOutcome::Denied,
            _ => UseOutcome::Invalid,
        })
    }
    async fn list(&self, user_id: i64, limit: usize) -> Result<Vec<Approval>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all
            .iter()
            .rev()
            .filter(|a| a.user_id == user_id)
            .take(limit)
            .cloned()
            .collect())
    }
    async fn decide(
        &self,
        user_id: i64,
        id: i64,
        allow: bool,
        now: SystemTime,
    ) -> Result<Approval, DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = all
            .iter_mut()
            .find(|a| a.id == id && a.user_id == user_id && a.status_at(now) == ApprovalStatus::Pending)
            .ok_or_else(|| DomainError::NotFound("approval".into()))?;
        a.status = if allow {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Denied
        };
        a.decided_at = Some(now);
        Ok(a.clone())
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }
}

fn state() -> ApprovalsState {
    let store = Arc::new(Memory::default());
    let clock: Arc<dyn Clock> = Arc::new(Fixed);
    ApprovalsState {
        hold: HoldAction::new(store.clone(), clock.clone()),
        use_approval: UseApproval::new(store.clone(), clock.clone()),
        list: ListApprovals::new(store.clone(), clock.clone()),
        decide: DecideApproval::new(store, clock),
    }
}

fn lucas() -> User {
    User {
        id: 1,
        username: Username::parse("lucas").unwrap(),
        role: Role::Admin,
    }
}

/// Stand-in routes behind the gate; `runs` counts the changes that really ran.
fn api(state: &ApprovalsState, options: Option<ApiTokenOptions>, runs: Arc<AtomicUsize>) -> Router {
    let (a, b, cloudflare, cloudflare_delete) = (runs.clone(), runs.clone(), runs.clone(), runs.clone());
    let routes = Router::new()
        .route(
            "/api/v1/apps/{id}",
            delete(move || async move {
                a.fetch_add(1, Ordering::SeqCst);
                "removed"
            }),
        )
        .route(
            "/api/v1/apps/{id}/restart",
            post(move || async move {
                b.fetch_add(1, Ordering::SeqCst);
                "restarted"
            }),
        )
        .route(
            "/api/v1/apps/{id}/protection/recover",
            post(move || async move {
                runs.fetch_add(1, Ordering::SeqCst);
                "restored"
            }),
        )
        .route("/api/v1/links", post(redaction::change_link))
        .route("/api/v1/apps/custom", post(previewability::must_stay_held))
        .route(
            "/api/v1/apps/custom/convert",
            post(previewability::must_stay_held),
        )
        .route("/api/v1/apps/{id}/compose", put(previewability::must_stay_held))
        .route("/api/v1/files/text", put(previewability::must_stay_held))
        .route("/api/v1/files/upload", post(previewability::must_stay_held))
        .route(
            "/api/v1/files/uploads/{id}",
            patch(previewability::must_stay_held),
        )
        .route("/api/v1/settings/wallpaper", put(previewability::must_stay_held))
        .route("/api/v1/store/sources", post(previewability::must_stay_held))
        .route(
            "/api/v1/cloudflare/connect",
            post(move || async move {
                cloudflare.fetch_add(1, Ordering::SeqCst);
                "connected"
            }),
        )
        .route(
            "/api/v1/cloudflare/tunnel",
            delete(move || async move {
                cloudflare_delete.fetch_add(1, Ordering::SeqCst);
                StatusCode::NO_CONTENT
            }),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            approvals::hold_sensitive,
        ));
    let routes = routes.layer(Extension(lucas()));
    match options {
        Some(options) => routes.layer(Extension(ApiTokenGrant {
            token_id: 7,
            scope: ApiTokenScope::Act,
            options,
        })),
        None => routes,
    }
}

fn owner(state: &ApprovalsState) -> Router {
    Router::new()
        .nest(approvals::PREFIX, approvals::routes(state.clone()))
        .layer(Extension(lucas()))
}

async fn send(app: Router, req: Request<Body>) -> (StatusCode, Value) {
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn remove(approval: Option<&str>) -> Request<Body> {
    let mut req = Request::delete("/api/v1/apps/jellyfin?deleteData=true");
    if let Some(id) = approval {
        req = req.header(approvals::APPROVAL_HEADER, id);
    }
    req.body(Body::empty()).unwrap()
}

fn restart() -> Request<Body> {
    Request::post("/api/v1/apps/jellyfin/restart")
        .body(Body::empty())
        .unwrap()
}

async fn answer(state: &ApprovalsState, id: &str, verb: &str) -> StatusCode {
    let uri = format!("{}/{id}/{verb}", approvals::PREFIX);
    send(owner(state), Request::post(&uri).body(Body::empty()).unwrap())
        .await
        .0
}

#[tokio::test]
async fn sessions_pass_and_everyday_token_changes_run() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    assert_eq!(
        send(api(&state, None, runs.clone()), remove(None)).await.0,
        StatusCode::OK
    );
    let token = api(&state, Some(ApiTokenOptions::default()), runs.clone());
    assert_eq!(send(token, restart()).await.0, StatusCode::OK);
    assert_eq!(runs.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_sensitive_change_runs_once_after_the_owner_allows_it() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let token = || api(&state, Some(ApiTokenOptions::default()), runs.clone());
    let (status, body) = send(token(), remove(None)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "approval_pending");
    let id = body["params"]["id"].as_str().unwrap().to_owned();
    assert_eq!(send(token(), remove(None)).await.1["params"]["id"], id.as_str());
    assert_eq!(
        send(token(), remove(Some(&id))).await.1["code"],
        "approval_pending"
    );

    let list = Request::get(approvals::PREFIX).body(Body::empty()).unwrap();
    let (_, listed) = send(owner(&state), list).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["status"], "pending");
    assert_eq!(listed[0]["path"], "/api/v1/apps/jellyfin?deleteData=true");

    assert_eq!(answer(&state, &id, "approve").await, StatusCode::OK);
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert_eq!(send(token(), remove(Some(&id))).await.0, StatusCode::OK);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(
        send(token(), remove(Some(&id))).await.1["code"],
        "approval_invalid"
    );
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_approval_fits_only_its_own_request_and_a_denial_sticks() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let token = || api(&state, Some(ApiTokenOptions::default()), runs.clone());
    let id = send(token(), remove(None)).await.1["params"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(answer(&state, &id, "approve").await, StatusCode::OK);
    let other = Request::delete("/api/v1/apps/immich")
        .header(approvals::APPROVAL_HEADER, &id)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(token(), other).await.1["code"], "approval_invalid");

    let second = Request::delete("/api/v1/apps/immich")
        .body(Body::empty())
        .unwrap();
    let id = send(token(), second).await.1["params"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(answer(&state, &id, "deny").await, StatusCode::OK);
    assert_eq!(answer(&state, &id, "approve").await, StatusCode::NOT_FOUND);
    let again = Request::delete("/api/v1/apps/immich")
        .header(approvals::APPROVAL_HEADER, &id)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(token(), again).await.1["code"], "approval_denied");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn simulation_describes_changes_and_never_runs_them() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let options = ApiTokenOptions {
        simulate: true,
        ..ApiTokenOptions::default()
    };
    let (status, body) = send(api(&state, Some(options), runs.clone()), remove(None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["simulated"], true);
    assert_eq!(body["method"], "DELETE");
    assert_eq!(body["needsApproval"], true);
    let (_, body) = send(api(&state, Some(options), runs.clone()), restart()).await;
    assert_eq!(body["needsApproval"], false);
    assert_eq!(runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_token_that_asks_first_waits_for_every_change() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let options = ApiTokenOptions {
        confirm_all: true,
        ..ApiTokenOptions::default()
    };
    let (status, body) = send(api(&state, Some(options), runs.clone()), restart()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "approval_pending");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn app_recovery_confirmation_does_not_replace_the_owners_approval() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let token = || api(&state, Some(ApiTokenOptions::default()), runs.clone());
    let request = |approval: Option<&str>| {
        let mut builder = Request::post("/api/v1/apps/photos/protection/recover");
        if let Some(id) = approval {
            builder = builder.header(approvals::APPROVAL_HEADER, id);
        }
        builder
            .body(Body::from(r#"{"planId":1,"snapshot":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","confirmed":true}"#))
            .unwrap()
    };
    let (status, body) = send(token(), request(None)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "approval_pending");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    let id = body["params"]["id"].as_str().unwrap();
    assert_eq!(answer(&state, id, "approve").await, StatusCode::OK);
    assert_eq!(send(token(), request(Some(id))).await.0, StatusCode::OK);
    assert_eq!(send(token(), request(Some(id))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_token_allowed_to_skip_approval_makes_sensitive_changes_at_once() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let options = ApiTokenOptions {
        skip_approval: true,
        ..ApiTokenOptions::default()
    };
    let (status, _) = send(api(&state, Some(options), runs.clone()), remove(None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let simulated = ApiTokenOptions {
        simulate: true,
        ..options
    };
    let (_, body) = send(api(&state, Some(simulated), runs.clone()), remove(None)).await;
    assert_eq!(body["needsApproval"], false);
}

#[tokio::test]
async fn asking_before_every_change_wins_over_skipping_approval() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let options = ApiTokenOptions {
        confirm_all: true,
        skip_approval: true,
        ..ApiTokenOptions::default()
    };
    let (status, body) = send(api(&state, Some(options), runs.clone()), remove(None)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "approval_pending");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn cloudflare_connect_needs_approval_and_its_credentials_stay_private() {
    let (mut state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let notified = Arc::new(redaction::Notified::default());
    state.hold = state.hold.with_notifier(notified.clone());
    let token = |opts| api(&state, Some(opts), runs.clone());
    let request = |approval: Option<&str>, credential: &str| {
        let mut req = Request::post("/api/v1/cloudflare/connect");
        if let Some(id) = approval {
            req = req.header(approvals::APPROVAL_HEADER, id);
        }
        req.body(Body::from(
            serde_json::json!({ "apiToken": credential }).to_string(),
        ))
        .unwrap()
    };
    let secret = "synthetic-api-token-for-tests";
    let (status, pending) = send(token(ApiTokenOptions::default()), request(None, secret)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(pending["code"], "approval_pending");
    assert!(!pending.to_string().contains(secret));
    let id = pending["params"]["id"].as_str().unwrap();
    let list = Request::get(approvals::PREFIX).body(Body::empty()).unwrap();
    let (_, listed) = send(owner(&state), list).await;
    assert_eq!(listed[0]["path"], "/api/v1/cloudflare/connect");
    assert_eq!(listed[0]["body"], r#"{"apiToken":"[hidden]"}"#);
    assert!(!listed.to_string().contains(secret));
    let stored = state.list.execute(1).await.unwrap();
    assert_eq!(stored.len(), 1);
    assert!(!format!("{stored:?}").contains(secret));
    let notified = format!("{:?}", notified.0.lock().unwrap());
    assert!(notified.contains("/api/v1/cloudflare/connect"));
    assert!(!notified.contains(secret));

    let simulated = ApiTokenOptions {
        simulate: true,
        ..Default::default()
    };
    let (_, preview) = send(token(simulated), request(None, secret)).await;
    assert_eq!(preview["needsApproval"], true);
    assert_eq!(preview["body"], r#"{"apiToken":"[hidden]"}"#);
    assert!(!preview.to_string().contains(secret));
    assert_eq!(runs.load(Ordering::SeqCst), 0);

    assert_eq!(answer(&state, id, "approve").await, StatusCode::OK);
    let (_, changed) = send(token(ApiTokenOptions::default()), request(Some(id), "different")).await;
    assert_eq!(changed["code"], "approval_invalid");
    assert_eq!(
        send(token(ApiTokenOptions::default()), request(Some(id), secret))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn cloudflare_remote_delete_requires_api_token_approval() {
    let (state, runs) = (state(), Arc::new(AtomicUsize::new(0)));
    let token = || api(&state, Some(ApiTokenOptions::default()), runs.clone());
    let request = |approval: Option<&str>, remote: bool| {
        let mut req = Request::delete(format!("/api/v1/cloudflare/tunnel?deleteOnCloudflare={remote}"));
        if let Some(id) = approval {
            req = req.header(approvals::APPROVAL_HEADER, id);
        }
        req.body(Body::empty()).unwrap()
    };
    let (status, pending) = send(token(), request(None, true)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(pending["code"], "approval_pending");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    let id = pending["params"]["id"].as_str().unwrap();
    assert_eq!(answer(&state, id, "approve").await, StatusCode::OK);
    assert_eq!(
        send(token(), request(Some(id), false)).await.1["code"],
        "approval_invalid"
    );
    assert_eq!(
        send(token(), request(Some(id), true)).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
