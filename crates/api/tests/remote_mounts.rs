#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::protect;
use lar_api::remote_mounts::{self, RemoteMountsState};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::remote_mounts::{
    CreateRemoteMount, DeleteRemoteMount, DiscoverShares, ListRemoteMounts, MountRemote, RemoteMountDeps,
    UnmountRemote, UpdateRemoteMount,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::remote_mounts::{
    Host, MountTable, NetworkMounter, RemoteMount, RemoteMountId, RemoteMountRepository, RemoteMountSpec,
    ShareBrowser, ShareKind,
};
use serde_json::{Value, json};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

#[derive(Default)]
struct Repo(Mutex<Vec<RemoteMount>>);

fn not_found() -> DomainError {
    DomainError::NotFound("remote mount".into())
}

#[async_trait]
impl RemoteMountRepository for Repo {
    async fn list(&self) -> Result<Vec<RemoteMount>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn get(&self, id: RemoteMountId) -> Result<RemoteMount, DomainError> {
        self.list()
            .await?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(not_found)
    }
    async fn insert(&self, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        let mut rows = self.0.lock().unwrap();
        if rows.iter().any(|r| r.spec.name == spec.name) {
            return Err(DomainError::Conflict("name taken".into()));
        }
        let m = RemoteMount {
            id: rows.len() as i64 + 1,
            spec: spec.clone(),
            mount_point: None,
        };
        rows.push(m.clone());
        Ok(m)
    }
    async fn update(&self, id: RemoteMountId, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        let mut rows = self.0.lock().unwrap();
        let row = rows.iter_mut().find(|r| r.id == id).ok_or_else(not_found)?;
        row.spec = spec.clone();
        Ok(row.clone())
    }
    async fn set_mount_point(&self, id: RemoteMountId, at: Option<&Path>) -> Result<(), DomainError> {
        if let Some(r) = self.0.lock().unwrap().iter_mut().find(|r| r.id == id) {
            r.mount_point = at.map(Path::to_path_buf);
        }
        Ok(())
    }
    async fn delete(&self, id: RemoteMountId) -> Result<(), DomainError> {
        let mut rows = self.0.lock().unwrap();
        let before = rows.len();
        rows.retain(|r| r.id != id);
        if rows.len() == before {
            Err(not_found())
        } else {
            Ok(())
        }
    }
}

/// Mounter and mount table: SMB works, NFS has no helper, host `down` fails.
#[derive(Default)]
struct Mounter(Mutex<Vec<PathBuf>>);

#[async_trait]
impl NetworkMounter for Mounter {
    async fn helper_installed(&self, kind: ShareKind) -> bool {
        kind == ShareKind::Smb
    }
    async fn mount(&self, m: &RemoteMount, _: Option<&Path>) -> Result<PathBuf, DomainError> {
        if !self.helper_installed(m.spec.kind()).await {
            return Err(DomainError::Unavailable(m.spec.kind().helper()));
        }
        if m.spec.host.as_str() == "down" {
            return Err(DomainError::external("mount", "mount error(112): Host is down"));
        }
        let at = PathBuf::from("/DATA/Volumes").join(m.spec.name.as_str());
        self.0.lock().unwrap().push(at.clone());
        Ok(at)
    }
    async fn unmount(&self, at: &Path, _: bool) -> Result<(), DomainError> {
        self.0.lock().unwrap().retain(|p| p != at);
        Ok(())
    }
}

#[async_trait]
impl MountTable for Mounter {
    async fn mounted(&self, kind: ShareKind) -> Result<Vec<PathBuf>, DomainError> {
        Ok(if kind == ShareKind::Smb {
            self.0.lock().unwrap().clone()
        } else {
            vec![]
        })
    }
}

struct Browser;

#[async_trait]
impl ShareBrowser for Browser {
    async fn browse(&self, kind: ShareKind, host: &Host) -> Result<Vec<String>, DomainError> {
        match kind {
            ShareKind::Smb => Ok(vec![format!("Photos-{host}")]),
            ShareKind::Nfs => Err(DomainError::Unavailable("showmount")),
        }
    }
}

fn state() -> RemoteMountsState {
    let mounter = Arc::new(Mounter::default());
    let deps = RemoteMountDeps::new(Arc::new(Repo::default()), mounter.clone(), mounter);
    RemoteMountsState {
        list: ListRemoteMounts::new(deps.clone()),
        create: CreateRemoteMount::new(deps.clone()),
        update: UpdateRemoteMount::new(deps.clone()),
        delete: DeleteRemoteMount::new(deps.clone()),
        mount: MountRemote::new(deps.clone()),
        unmount: UnmountRemote::new(deps),
        discover: DiscoverShares::new(Arc::new(Browser)),
        tasks: tokio_util::task::TaskTracker::new(),
    }
}

fn app(state: RemoteMountsState) -> axum::Router {
    axum::Router::new().nest("/api/v1/remote-mounts", remote_mounts::routes(state))
}

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn nas() -> Value {
    json!({
        "name": "NAS", "kind": "smb", "host": "nas.local", "share": "Photos",
        "username": "lucas", "password": "s3cret,uid=0", "version": "3.0"
    })
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn creates_mounts_and_never_returns_the_password() {
    let app = app(state());
    let (status, json) = send(&app, "POST", "/api/v1/remote-mounts", Some(nas())).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["state"], "mounted");
    assert_eq!(json["mountPoint"], "/DATA/Volumes/NAS");
    assert_eq!(json["username"], "lucas");
    assert_eq!(json["hasPassword"], true);
    assert_eq!(json["autoMount"], true);
    assert_eq!(json["version"], "3.0");

    let (status, json) = send(&app, "GET", "/api/v1/remote-mounts", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["smbAvailable"], true);
    assert_eq!(json["nfsAvailable"], false);
    assert_eq!(json["mounts"][0]["name"], "NAS");
    assert!(!json.to_string().contains("s3cret"));
    assert!(json["mounts"][0].get("password").is_none());
}

#[tokio::test]
async fn failures_and_missing_helpers_are_states() {
    let app = app(state());
    let down = json!({ "name": "Down", "kind": "smb", "host": "down", "share": "x" });
    let (status, json) = send(&app, "POST", "/api/v1/remote-mounts", Some(down)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["state"], "error");
    assert!(json["error"].as_str().unwrap().contains("Host is down"));
    assert_eq!(json["hasPassword"], false);

    let nfs = json!({ "name": "Backup", "kind": "nfs", "host": "nas", "share": "/srv" });
    let (status, json) = send(&app, "POST", "/api/v1/remote-mounts", Some(nfs)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["state"], "helperMissing");
    assert_eq!(json["missingPackage"], "nfs-common");
}

#[tokio::test]
async fn rejects_values_that_could_inject_mount_options() {
    let app = app(state());
    for (field, value) in [
        ("host", "nas,uid=0"),
        ("host", "-oexec"),
        ("share", "Photos,suid"),
        ("username", "a,uid=0"),
        ("name", "../etc"),
        ("version", "3.0,sec=none"),
        ("password", "a\nusername=root"),
    ] {
        let mut body = nas();
        body[field] = json!(value);
        let (status, json) = send(&app, "POST", "/api/v1/remote-mounts", Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{field}={value:?}");
        assert_eq!(json["code"], "invalid");
    }
    let (_, json) = send(&app, "GET", "/api/v1/remote-mounts", None).await;
    assert_eq!(json["mounts"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn duplicate_name_is_a_conflict() {
    let app = app(state());
    send(&app, "POST", "/api/v1/remote-mounts", Some(nas())).await;
    let (status, json) = send(&app, "POST", "/api/v1/remote-mounts", Some(nas())).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["code"], "conflict");
}

#[tokio::test]
async fn unmount_mount_update_and_delete() {
    let app = app(state());
    send(&app, "POST", "/api/v1/remote-mounts", Some(nas())).await;

    let (status, json) = send(&app, "POST", "/api/v1/remote-mounts/1/unmount", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["state"], "unmounted");
    let (status, _) = send(&app, "POST", "/api/v1/remote-mounts/1/unmount?force=true", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "not mounted");

    let (status, json) = send(&app, "POST", "/api/v1/remote-mounts/1/mount", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["state"], "mounted");
    let (status, _) = send(&app, "POST", "/api/v1/remote-mounts/1/mount", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "already mounted");

    let patch = json!({ "name": "Home", "username": "", "readOnly": true });
    let (status, json) = send(&app, "PATCH", "/api/v1/remote-mounts/1", Some(patch)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["mountPoint"], "/DATA/Volumes/Home");
    assert_eq!(json["username"], Value::Null);
    assert_eq!(json["hasPassword"], false);
    assert_eq!(json["readOnly"], true);
    let (status, _) = send(
        &app,
        "PATCH",
        "/api/v1/remote-mounts/1",
        Some(json!({ "host": "a b" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = send(&app, "DELETE", "/api/v1/remote-mounts/1?force=true", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for (method, uri) in [
        ("DELETE", "/api/v1/remote-mounts/1"),
        ("POST", "/api/v1/remote-mounts/1/mount"),
        ("POST", "/api/v1/remote-mounts/1/unmount"),
    ] {
        let (status, _) = send(&app, method, uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
    }
}

#[tokio::test]
async fn discovers_shares() {
    let app = app(state());
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/remote-mounts/discover",
        Some(json!({ "host": "nas", "kind": "smb" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["shares"], json!(["Photos-nas"]));
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/remote-mounts/discover",
        Some(json!({ "host": "nas", "kind": "nfs" })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/remote-mounts/discover",
        Some(json!({ "host": "-L x", "kind": "smb" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// ---- session ----------------------------------------------------------------

/// Auth ports with no users and no sessions: every protected request is anonymous.
struct NoOne;

#[async_trait]
impl UserRepository for NoOne {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}

#[async_trait]
impl SessionStore for NoOne {
    async fn create(
        &self,
        _: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn find_user(&self, _: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(None)
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl PasswordHasher for NoOne {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

impl Clock for NoOne {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

impl TokenSource for NoOne {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([1; 32]))
    }
}

#[tokio::test]
async fn needs_a_session() {
    let no = Arc::new(NoOne);
    let authenticate = Authenticate::new(no.clone(), no.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(no.clone(), authenticate.clone()),
        setup: SetupAdmin::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        login: Login::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        logout: Logout::new(no),
        authenticate,
    };
    let app = protect(app(state()), auth);
    for (method, uri, body) in [
        ("GET", "/api/v1/remote-mounts", None),
        ("POST", "/api/v1/remote-mounts", Some(nas())),
        ("PATCH", "/api/v1/remote-mounts/1", Some(json!({}))),
        ("DELETE", "/api/v1/remote-mounts/1", None),
        ("POST", "/api/v1/remote-mounts/1/mount", None),
        ("POST", "/api/v1/remote-mounts/1/unmount", None),
        (
            "POST",
            "/api/v1/remote-mounts/discover",
            Some(json!({ "host": "nas", "kind": "smb" })),
        ),
    ] {
        let (status, json) = send(&app, method, uri, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(json["code"], "unauthorized");
    }
}
