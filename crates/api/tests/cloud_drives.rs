#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::cloud_drives::{self, CloudDrivesState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::cloud_drives::{
    CloudDriveDeps, CreateCloudDrive, DeleteCloudDrive, FinishSignIn, ListCloudDrives, MountCloudDrive,
    StartSignIn, UnmountCloudDrive, UpdateCloudDrive,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::cloud_drives::{
    AuthCallback, AuthorizationPrompt, Authorizer, CloudConfigStore, CloudDrive, CloudDriveId,
    CloudDriveRepository, CloudDriveSpec, CloudMounter, CloudProvider, OAuthClient, OAuthToken,
    PendingAuthorization, ProcessState,
};
use serde_json::{Value, json};
use tower::ServiceExt;

const TOKEN: &str = r#"{"access_token":"ya29.SECRET","refresh_token":"1//REFRESH"}"#;
const ANSWER: &str = "http://127.0.0.1:53682/?state=st&code=4/abc";

// ---- fake ports -------------------------------------------------------------

#[derive(Default)]
struct Repo(Mutex<Vec<CloudDrive>>);

fn not_found() -> DomainError {
    DomainError::NotFound("cloud drive".into())
}

#[async_trait]
impl CloudDriveRepository for Repo {
    async fn list(&self) -> Result<Vec<CloudDrive>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn get(&self, id: CloudDriveId) -> Result<CloudDrive, DomainError> {
        self.list()
            .await?
            .into_iter()
            .find(|d| d.id == id)
            .ok_or_else(not_found)
    }
    async fn insert(&self, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
        let mut rows = self.0.lock().unwrap();
        if rows.iter().any(|d| d.spec.name == spec.name) {
            return Err(DomainError::Conflict("name taken".into()));
        }
        let d = CloudDrive {
            id: rows.len() as i64 + 1,
            spec: spec.clone(),
            mount_point: None,
        };
        rows.push(d.clone());
        Ok(d)
    }
    async fn update(&self, id: CloudDriveId, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
        let mut rows = self.0.lock().unwrap();
        let row = rows.iter_mut().find(|d| d.id == id).ok_or_else(not_found)?;
        row.spec = spec.clone();
        Ok(row.clone())
    }
    async fn set_mount_point(&self, id: CloudDriveId, at: Option<&Path>) -> Result<(), DomainError> {
        if let Some(d) = self.0.lock().unwrap().iter_mut().find(|d| d.id == id) {
            d.mount_point = at.map(Path::to_path_buf);
        }
        Ok(())
    }
    async fn delete(&self, id: CloudDriveId) -> Result<(), DomainError> {
        let mut rows = self.0.lock().unwrap();
        let before = rows.len();
        rows.retain(|d| d.id != id);
        if rows.len() == before {
            Err(not_found())
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
struct Configs(Mutex<HashMap<CloudDriveId, String>>);

#[async_trait]
impl CloudConfigStore for Configs {
    async fn exists(&self, id: CloudDriveId) -> Result<bool, DomainError> {
        Ok(self.0.lock().unwrap().contains_key(&id))
    }
    async fn write(&self, id: CloudDriveId, text: &str) -> Result<(), DomainError> {
        self.0.lock().unwrap().insert(id, text.to_owned());
        Ok(())
    }
    async fn remove(&self, id: CloudDriveId) -> Result<(), DomainError> {
        self.0.lock().unwrap().remove(&id);
        Ok(())
    }
}

/// Mounts under `/DATA/Volumes/<name>`.
#[derive(Default)]
struct Mounter(Mutex<HashMap<CloudDriveId, PathBuf>>);

#[async_trait]
impl CloudMounter for Mounter {
    async fn missing_helpers(&self) -> Vec<&'static str> {
        vec![]
    }
    async fn live_mounts(&self) -> Result<Vec<PathBuf>, DomainError> {
        Ok(self.0.lock().unwrap().values().cloned().collect())
    }
    fn process_state(&self, id: CloudDriveId) -> ProcessState {
        if self.0.lock().unwrap().contains_key(&id) {
            ProcessState::Running
        } else {
            ProcessState::Stopped
        }
    }
    async fn mount(&self, d: &CloudDrive, _: Option<&Path>) -> Result<PathBuf, DomainError> {
        let at = PathBuf::from("/DATA/Volumes").join(d.spec.name.as_str());
        self.0.lock().unwrap().insert(d.id, at.clone());
        Ok(at)
    }
    async fn unmount(&self, id: CloudDriveId, _: &Path, _: bool) -> Result<(), DomainError> {
        self.0.lock().unwrap().remove(&id);
        Ok(())
    }
}

/// Sign-ins with state `st`; `rclone` is "missing" for a drive named `NoRclone`.
struct Auth;

#[derive(Debug)]
struct Pending(AuthorizationPrompt);

#[async_trait]
impl PendingAuthorization for Pending {
    fn prompt(&self) -> &AuthorizationPrompt {
        &self.0
    }
    async fn complete(self: Box<Self>, cb: &AuthCallback) -> Result<OAuthToken, DomainError> {
        if cb.query().contains("code=bad") {
            return Err(DomainError::Invalid("Google did not accept the sign-in".into()));
        }
        OAuthToken::parse(TOKEN)
    }
}

#[async_trait]
impl Authorizer for Auth {
    async fn begin(
        &self,
        _: CloudProvider,
        client: Option<&OAuthClient>,
    ) -> Result<Box<dyn PendingAuthorization>, DomainError> {
        if client.is_some_and(|c| c.id() == "norclone") {
            return Err(DomainError::Unavailable("rclone"));
        }
        Ok(Box::new(Pending(AuthorizationPrompt {
            auth_url: "https://accounts.google.com/o/oauth2/auth?state=st".into(),
            state: "st".into(),
            expires_in: Duration::from_secs(600),
        })))
    }
}

fn state() -> CloudDrivesState {
    let deps = CloudDriveDeps::new(
        Arc::new(Repo::default()),
        Arc::new(Configs::default()),
        Arc::new(Mounter::default()),
        Arc::new(Auth),
    );
    CloudDrivesState {
        list: ListCloudDrives::new(deps.clone()),
        create: CreateCloudDrive::new(deps.clone()),
        start_sign_in: StartSignIn::new(deps.clone()),
        finish_sign_in: FinishSignIn::new(deps.clone()),
        update: UpdateCloudDrive::new(deps.clone()),
        delete: DeleteCloudDrive::new(deps.clone()),
        mount: MountCloudDrive::new(deps.clone()),
        unmount: UnmountCloudDrive::new(deps),
    }
}

fn app(state: CloudDrivesState) -> axum::Router {
    axum::Router::new().nest("/api/v1/cloud-drives", cloud_drives::routes(state))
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

/// A create body with the user's own OAuth client.
fn drive(name: &str) -> Value {
    json!({ "name": name, "clientId": "id.apps.googleusercontent.com", "clientSecret": "GOCSPX-x" })
}

fn assert_no_secret(json: &Value) {
    let text = json.to_string();
    for secret in ["SECRET", "REFRESH", "GOCSPX"] {
        assert!(!text.contains(secret), "{text}");
    }
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn connects_through_the_copied_address_and_mounts() {
    let app = app(state());
    let (status, json) = send(&app, "POST", "/api/v1/cloud-drives", Some(drive("Google Drive"))).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["drive"]["state"], "notConnected");
    assert_eq!(json["drive"]["provider"], "googleDrive");
    assert_eq!(json["drive"]["autoMount"], true);
    assert!(
        json["signIn"]["authUrl"]
            .as_str()
            .unwrap()
            .starts_with("https://accounts.google.com/")
    );
    assert_eq!(json["signIn"]["expiresInSeconds"], 600);
    assert_eq!(json["signInError"], Value::Null);

    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/cloud-drives/1/authorize",
        Some(json!({ "redirectUrl": ANSWER })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["state"], "mounted");
    assert_eq!(json["mountPoint"], "/DATA/Volumes/Google Drive");
    assert_no_secret(&json);

    let (status, json) = send(&app, "GET", "/api/v1/cloud-drives", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["missingPackages"], json!([]));
    assert_eq!(json["drives"][0]["state"], "mounted");
    assert_no_secret(&json);
}

#[tokio::test]
async fn bad_answers_are_refused() {
    let app = app(state());
    send(&app, "POST", "/api/v1/cloud-drives", Some(drive("Drive"))).await;
    for (body, expected) in [
        (
            json!({ "redirectUrl": "http://evil.example/?state=st&code=c" }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "redirectUrl": "http://127.0.0.1:53682/?state=other&code=c" }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "redirectUrl": ANSWER, "token": TOKEN }),
            StatusCode::BAD_REQUEST,
        ),
        (json!({}), StatusCode::BAD_REQUEST),
        (
            json!({ "token": "{\"access_token\":\"a\"}" }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "token": TOKEN, "clientId": "a\nscope = x", "clientSecret": "s" }),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (status, json) = send(
            &app,
            "POST",
            "/api/v1/cloud-drives/1/authorize",
            Some(body.clone()),
        )
        .await;
        assert_eq!(status, expected, "{body}");
        assert_eq!(json["code"], "invalid");
    }
    // Google refused the code: the sign-in is used up.
    let bad = json!({ "redirectUrl": "http://127.0.0.1:53682/?state=st&code=bad" });
    let (status, _) = send(&app, "POST", "/api/v1/cloud-drives/1/authorize", Some(bad)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/cloud-drives/1/authorize",
        Some(json!({ "redirectUrl": ANSWER })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["code"], "conflict");
    // Start again, then it works.
    let (status, json) = send(&app, "POST", "/api/v1/cloud-drives/1/connect", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(json["authUrl"].is_string());
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/cloud-drives/1/authorize",
        Some(json!({ "redirectUrl": ANSWER })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_pasted_token_connects_too() {
    let app = app(state());
    let mut created = drive("Drive");
    created["readOnly"] = json!(true);
    created["autoMount"] = json!(false);
    send(&app, "POST", "/api/v1/cloud-drives", Some(created)).await;
    let pasted = format!("Paste the following into your remote machine --->\n{TOKEN}\n<---End paste");
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/cloud-drives/1/authorize",
        Some(json!({ "token": pasted, "clientId": "other.apps.googleusercontent.com", "clientSecret": "GOCSPX-y" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["state"], "mounted");
    assert_eq!(json["readOnly"], true);
    assert_eq!(json["clientId"], "other.apps.googleusercontent.com");
    assert_no_secret(&json);
}

#[tokio::test]
async fn validation_and_missing_rclone() {
    let app = app(state());
    for body in [
        json!({ "name": "../etc", "clientId": "a", "clientSecret": "b" }),
        json!({ "name": "D" }),
        json!({ "name": "D", "clientId": "only-id" }),
        json!({ "name": "D", "clientId": "-x", "clientSecret": "s" }),
    ] {
        let (status, json) = send(&app, "POST", "/api/v1/cloud-drives", Some(body.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(json["code"], "invalid");
    }
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/cloud-drives",
        Some(json!({ "name": "D", "clientId": "norclone", "clientSecret": "s" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["signIn"], Value::Null);
    assert!(json["signInError"].as_str().unwrap().contains("rclone"));
    let (status, _) = send(&app, "POST", "/api/v1/cloud-drives", Some(drive("D"))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = send(&app, "POST", "/api/v1/cloud-drives/1/mount", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "not connected");
}

#[tokio::test]
async fn unmount_mount_update_and_delete() {
    let app = app(state());
    send(&app, "POST", "/api/v1/cloud-drives", Some(drive("Drive"))).await;
    send(
        &app,
        "POST",
        "/api/v1/cloud-drives/1/authorize",
        Some(json!({ "redirectUrl": ANSWER })),
    )
    .await;

    let (status, json) = send(&app, "POST", "/api/v1/cloud-drives/1/unmount", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["state"], "connected");
    let (status, _) = send(&app, "POST", "/api/v1/cloud-drives/1/unmount?force=true", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, json) = send(&app, "POST", "/api/v1/cloud-drives/1/mount", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["state"], "mounted");

    let (status, json) = send(
        &app,
        "PATCH",
        "/api/v1/cloud-drives/1",
        Some(json!({ "name": "Google", "autoMount": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["mountPoint"], "/DATA/Volumes/Google");
    assert_eq!(json["autoMount"], false);
    let (status, _) = send(
        &app,
        "PATCH",
        "/api/v1/cloud-drives/1",
        Some(json!({ "name": "a/b" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = send(&app, "DELETE", "/api/v1/cloud-drives/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for (method, uri) in [
        ("DELETE", "/api/v1/cloud-drives/1"),
        ("POST", "/api/v1/cloud-drives/1/mount"),
        ("POST", "/api/v1/cloud-drives/1/unmount"),
        ("POST", "/api/v1/cloud-drives/1/connect"),
    ] {
        let (status, _) = send(&app, method, uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
    }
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
        ("GET", "/api/v1/cloud-drives", None),
        ("POST", "/api/v1/cloud-drives", Some(drive("Drive"))),
        ("PATCH", "/api/v1/cloud-drives/1", Some(json!({}))),
        ("DELETE", "/api/v1/cloud-drives/1", None),
        ("POST", "/api/v1/cloud-drives/1/connect", None),
        (
            "POST",
            "/api/v1/cloud-drives/1/authorize",
            Some(json!({ "redirectUrl": ANSWER })),
        ),
        ("POST", "/api/v1/cloud-drives/1/mount", None),
        ("POST", "/api/v1/cloud-drives/1/unmount", None),
    ] {
        let (status, json) = send(&app, method, uri, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(json["code"], "unauthorized");
    }
}
