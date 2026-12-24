#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::{Extension, Router};
use http_body_util::BodyExt;
use lar_api::factory_reset::{self, FactoryResetState};
use lar_application::cloudflare::{ForgetCloudflare, TunnelLock};
use lar_application::factory_reset::{FactoryReset, FactoryResetPorts};
use lar_application::gateway::ProxyTrust;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, ComposeLine, ComposeProject, ComposeRunner, InstalledApp};
use lar_domain::auth::{Credentials, Password, PasswordHasher, User, UserRepository, Username};
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    CloudflareCredential, CloudflareDisplayName, ConnectorState, CredentialStatus, SavedCredential,
    SavedTunnel, TunnelConnector, TunnelStore, TunnelToken,
};
use lar_domain::factory_reset::{BackupName, OldState, ResetStager, ServerRestart};
use serde_json::{Value, json};
use tower::ServiceExt;

const PASSWORD: &str = "correct horse";

fn lucas() -> User {
    User {
        id: 1,
        username: Username::parse("lucas").unwrap(),
        role: lar_domain::auth::Role::Admin,
    }
}

struct Users;

#[async_trait]
impl UserRepository for Users {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        unimplemented!()
    }
    async fn find_credentials(&self, name: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok((name == &lucas().username).then(|| Credentials {
            user: lucas(),
            password_hash: format!("hashed:{PASSWORD}"),
        }))
    }
}

struct Hasher;

#[async_trait]
impl PasswordHasher for Hasher {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        unimplemented!()
    }
    async fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        Ok(hash == Some(format!("hashed:{password}").as_str()))
    }
}

/// No apps installed: the reset then only stages and restarts.
struct NoApps;

#[async_trait]
impl AppRepository for NoApps {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(vec![])
    }
    async fn get(&self, _: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(None)
    }
    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
        unimplemented!()
    }
}

#[derive(Default)]
struct Compose(Mutex<Vec<String>>);

#[async_trait]
impl ComposeRunner for Compose {
    async fn up(
        &self,
        _: &ComposeProject,
        _: &Path,
        _: &(dyn Fn(ComposeLine) + Send + Sync),
    ) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn down(&self, p: &ComposeProject, _: Option<&Path>, _: bool) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(p.as_str().to_owned());
        Ok(())
    }
}

/// A server that never connected to Cloudflare.
struct NoCloudflare;

#[async_trait]
impl TunnelStore for NoCloudflare {
    async fn load_saved(&self) -> Result<Option<SavedTunnel>, DomainError> {
        Ok(None)
    }
    async fn save_connection(
        &self,
        _: &TunnelToken,
        _: Option<&CloudflareDisplayName>,
        _: bool,
    ) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn clear(&self) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl TunnelConnector for NoCloudflare {
    async fn state(&self) -> Result<ConnectorState, DomainError> {
        Ok(ConnectorState::Absent)
    }
    async fn start(&self, _: &TunnelToken) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn stop(&self) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl CloudflareCredential for NoCloudflare {
    async fn token(&self) -> Result<Option<ApiToken>, DomainError> {
        Ok(None)
    }
    async fn status(&self) -> Result<CredentialStatus, DomainError> {
        Ok(SavedCredential::None.status())
    }
    async fn replace_key(&self, _: &ApiToken) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn forget(&self) -> Result<(), DomainError> {
        Ok(())
    }
}

#[derive(Default)]
struct Stager(AtomicUsize);

#[async_trait]
impl ResetStager for Stager {
    async fn stage(&self, _: OldState) -> Result<BackupName, DomainError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        BackupName::parse("factory-reset-20261211T000000Z")
    }
}

#[derive(Default)]
struct Restart(AtomicUsize);

impl ServerRestart for Restart {
    fn restart(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn app(stager: Arc<Stager>, restart: Arc<Restart>) -> Router {
    let reset = FactoryReset::new(FactoryResetPorts {
        users: Arc::new(Users),
        hasher: Arc::new(Hasher),
        apps: Arc::new(NoApps),
        compose: Arc::new(Compose::default()),
        cloudflare: ForgetCloudflare::new(
            Arc::new(NoCloudflare),
            Arc::new(NoCloudflare),
            ProxyTrust::default(),
            TunnelLock::default(),
            Arc::new(NoCloudflare),
        ),
        stager,
        restart,
    });
    let state = FactoryResetState {
        reset,
        run_delay: Duration::ZERO,
    };
    // The session middleware puts the signed-in user here; see `lar_api::protect`.
    Router::new()
        .nest("/api/v1/factory-reset", factory_reset::routes(state))
        .layer(Extension(lucas()))
}

async fn post(app: Router, body: Value) -> (StatusCode, Value) {
    let req = Request::post("/api/v1/factory-reset")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn the_right_password_stages_the_reset_and_restarts() {
    let (stager, restart) = (Arc::new(Stager::default()), Arc::new(Restart::default()));
    let (status, body) = post(
        app(stager.clone(), restart.clone()),
        json!({ "password": PASSWORD }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body, json!({ "backup": "factory-reset-20261211T000000Z" }));
    assert_eq!(stager.0.load(Ordering::SeqCst), 1);
    for _ in 0..100 {
        if restart.0.load(Ordering::SeqCst) == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the server was never restarted");
}

#[tokio::test]
async fn erasing_the_backup_too_names_no_folder() {
    let (stager, restart) = (Arc::new(Stager::default()), Arc::new(Restart::default()));
    let (status, body) = post(
        app(stager, restart),
        json!({ "password": PASSWORD, "eraseBackup": true }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body, json!({ "backup": null }));
}

#[tokio::test]
async fn a_wrong_password_is_refused_with_its_code() {
    let (stager, restart) = (Arc::new(Stager::default()), Arc::new(Restart::default()));
    let (status, body) = post(
        app(stager.clone(), restart.clone()),
        json!({ "password": "nope" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "factory_reset_wrong_password");
    assert_eq!(stager.0.load(Ordering::SeqCst), 0);
    assert_eq!(restart.0.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_body_without_a_password_is_refused() {
    let (stager, restart) = (Arc::new(Stager::default()), Arc::new(Restart::default()));
    let (status, _) = post(app(stager.clone(), restart), json!({})).await;
    assert!(status.is_client_error(), "{status}");
    assert_eq!(stager.0.load(Ordering::SeqCst), 0);
}
