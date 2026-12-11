#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod no_session;
}

use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::ssh::{self, SshState};
use lar_application::ssh::{GetSshAccess, UpdateSshAccess};
use lar_application::tailscale::GetTailscaleStatus;
use lar_domain::DomainError;
use lar_domain::certificates::Issued;
use lar_domain::ssh::{SshService, SshStatus};
use lar_domain::tailscale::{ServedPort, TailscaleClient, TailscaleState, TailscaleStatus, UpOptions};
use serde_json::{Value, json};
use support::no_session::without_session;
use tower::ServiceExt;

/// The SSH server in memory, recording changes.
#[derive(Default)]
struct Ssh {
    status: Mutex<SshStatus>,
    log: Mutex<Vec<String>>,
}

#[async_trait]
impl SshService for Ssh {
    async fn status(&self) -> Result<SshStatus, DomainError> {
        Ok(*self.status.lock().unwrap())
    }
    async fn set_running(&self, on: bool) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("running {on}"));
        let mut s = self.status.lock().unwrap();
        s.running = on;
        s.enabled_at_boot = on;
        Ok(())
    }
    async fn set_tailnet_only(&self, on: bool) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("tailnet_only {on}"));
        self.status.lock().unwrap().tailnet_only = on;
        Ok(())
    }
}

/// A Tailscale client that only answers its status.
struct Tailnet(TailscaleStatus);

#[async_trait]
impl TailscaleClient for Tailnet {
    async fn status(&self) -> Result<TailscaleStatus, DomainError> {
        Ok(self.0.clone())
    }
    async fn install(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn start_service(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn up(&self, _: &UpOptions) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn down(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn logout(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn certificate(&self, _: &str) -> Result<Issued, DomainError> {
        unreachable!()
    }
    async fn served(&self) -> Result<Vec<ServedPort>, DomainError> {
        unreachable!()
    }
    async fn ports_in_use(&self) -> Result<Vec<u16>, DomainError> {
        unreachable!()
    }
    async fn serve(&self, _: &ServedPort) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn unserve(&self, _: u16) -> Result<(), DomainError> {
        unreachable!()
    }
}

fn app(ssh: Arc<Ssh>, on_tailnet: bool) -> Router {
    let mut status = TailscaleStatus::only(TailscaleState::Running);
    if on_tailnet {
        status.ips = vec![IpAddr::V4(Ipv4Addr::new(100, 64, 0, 7))];
    }
    let tailscale = GetTailscaleStatus::new(Arc::new(Tailnet(status)));
    let state = SshState {
        get: GetSshAccess::new(ssh.clone(), tailscale.clone()),
        update: UpdateSshAccess::new(ssh, tailscale),
    };
    Router::new().nest("/api/v1/ssh", ssh::routes(state))
}

fn installed() -> Arc<Ssh> {
    let ssh = Ssh::default();
    ssh.status.lock().unwrap().installed = true;
    Arc::new(ssh)
}

async fn call(app: Router, method: &str, body: Option<Value>) -> (StatusCode, Value) {
    let request = Request::builder().method(method).uri("/api/v1/ssh");
    let request = match body {
        Some(b) => request
            .header("content-type", "application/json")
            .body(Body::from(b.to_string())),
        None => request.body(Body::empty()),
    };
    let response = app.oneshot(request.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn shows_the_server_and_the_tailnet() {
    let (status, body) = call(app(installed(), true), "GET", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "installed": true, "enabled": false, "running": false, "enabledAtBoot": false,
            "tailnetOnly": false, "tailnetConnected": true
        })
    );
}

#[tokio::test]
async fn turns_on_limited_to_the_tailnet() {
    let ssh = installed();
    let (status, body) = call(
        app(ssh.clone(), true),
        "PUT",
        Some(json!({ "enabled": true, "tailnetOnly": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["enabled"], true);
    assert_eq!(body["tailnetOnly"], true);
    assert_eq!(*ssh.log.lock().unwrap(), ["tailnet_only true", "running true"]);
}

#[tokio::test]
async fn refuses_the_restriction_off_the_tailnet() {
    let ssh = installed();
    let (status, body) = call(
        app(ssh.clone(), false),
        "PUT",
        Some(json!({ "enabled": true, "tailnetOnly": true })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "ssh_tailnet_not_connected");
    assert!(ssh.log.lock().unwrap().is_empty());
}

#[tokio::test]
async fn without_sshd_answers_503_with_its_code() {
    let (status, body) = call(
        app(Arc::new(Ssh::default()), true),
        "PUT",
        Some(json!({ "enabled": true, "tailnetOnly": false })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "ssh_not_installed");
}

#[tokio::test]
async fn rejects_a_partial_or_unknown_body() {
    let (status, _) = call(app(installed(), true), "PUT", Some(json!({ "enabled": true }))).await;
    assert!(status.is_client_error());
    let (status, _) = call(
        app(installed(), true),
        "PUT",
        Some(json!({ "enabled": true, "tailnetOnly": false, "port": 22 })),
    )
    .await;
    assert!(status.is_client_error());
}

#[tokio::test]
async fn needs_a_session() {
    let response = without_session(app(installed(), true))
        .oneshot(Request::get("/api/v1/ssh").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
