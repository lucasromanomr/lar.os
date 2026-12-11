#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::shares::{self, SharesState};
use lar_api::{protect, trial};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::shares::{
    CreateShare, DeleteShare, GetTimeMachine, ListShares, SetSmbPassword, SetTimeMachine, SetUpSamba,
    SharesCoordinator, UpdateShare,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::files::RelativePath;
use lar_domain::shares::{
    IncludeChange, SambaConfig, SambaService, SambaUsers, Share, ShareFolders, ShareId, ShareSpec,
    ShareStore, SmbPassword, TimeMachine,
};
use serde_json::{Value, json};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

#[derive(Default)]
struct Store(Mutex<(Vec<Share>, i64, Option<TimeMachine>)>);

#[async_trait]
impl ShareStore for Store {
    async fn list(&self) -> Result<Vec<Share>, DomainError> {
        Ok(self.0.lock().unwrap().0.clone())
    }
    async fn insert(&self, spec: &ShareSpec) -> Result<Share, DomainError> {
        let mut s = self.0.lock().unwrap();
        s.1 += 1;
        let share = Share {
            id: ShareId(s.1),
            spec: spec.clone(),
        };
        s.0.push(share.clone());
        Ok(share)
    }
    async fn update(&self, share: &Share) -> Result<(), DomainError> {
        let mut s = self.0.lock().unwrap();
        let slot = s.0.iter_mut().find(|x| x.id == share.id).unwrap();
        *slot = share.clone();
        Ok(())
    }
    async fn delete(&self, id: ShareId) -> Result<(), DomainError> {
        self.0.lock().unwrap().0.retain(|s| s.id != id);
        Ok(())
    }
    async fn time_machine(&self) -> Result<TimeMachine, DomainError> {
        Ok(self.0.lock().unwrap().2.clone().unwrap_or_default())
    }
    async fn save_time_machine(&self, tm: &TimeMachine) -> Result<(), DomainError> {
        self.0.lock().unwrap().2 = Some(tm.clone());
        Ok(())
    }
}

/// Every folder exists under `/DATA` except `missing`.
struct Folders;

#[async_trait]
impl ShareFolders for Folders {
    async fn resolve(&self, path: &RelativePath) -> Result<String, DomainError> {
        if path.as_str() == "missing" {
            return Err(DomainError::NotFound(path.to_string()));
        }
        Ok(format!("/DATA/{path}"))
    }
}

/// Samba as on this container: not installed. Installs are recorded anyway.
#[derive(Default)]
struct Samba {
    installed: bool,
    files: Mutex<Vec<String>>,
    passwords: Mutex<Vec<String>>,
    /// smb.conf already includes our file.
    included: AtomicBool,
    /// Adding the include fails this way: `missing`, `refused` or `no-testparm`.
    setup_fails: Option<&'static str>,
    /// smbd can be neither reloaded nor restarted.
    stuck: bool,
}

impl Samba {
    fn installed() -> Self {
        Self {
            installed: true,
            ..Self::default()
        }
    }
}

#[async_trait]
impl SambaConfig for Samba {
    async fn validate(&self, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
    async fn install(&self, text: &str) -> Result<(), DomainError> {
        self.files.lock().unwrap().push(text.to_owned());
        Ok(())
    }
    fn path(&self) -> &str {
        "/etc/samba/lar.conf"
    }
    async fn is_included(&self) -> Result<bool, DomainError> {
        Ok(self.included.load(Ordering::SeqCst))
    }
    async fn add_include(&self) -> Result<IncludeChange, DomainError> {
        match self.setup_fails {
            Some("missing") => Err(DomainError::NotFound("/etc/samba/smb.conf".into())),
            Some("refused") => Err(DomainError::Invalid("Samba refused smb.conf".into())),
            Some(_) => Err(DomainError::Unavailable("testparm")),
            None if self.included.swap(true, Ordering::SeqCst) => Ok(IncludeChange::AlreadyPresent),
            None => Ok(IncludeChange::Added),
        }
    }
}

#[async_trait]
impl SambaService for Samba {
    async fn installed(&self) -> bool {
        self.installed
    }
    async fn running(&self) -> bool {
        self.installed
    }
    async fn reload(&self) -> Result<(), DomainError> {
        if self.stuck {
            return Err(DomainError::external("smbcontrol", "smbd not running"));
        }
        Ok(())
    }
    async fn restart(&self) -> Result<(), DomainError> {
        if self.stuck {
            return Err(DomainError::external("systemctl", "smbd failed"));
        }
        Ok(())
    }
    async fn close_share(&self, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl SambaUsers for Samba {
    async fn set_password(&self, user: &Username, password: &SmbPassword) -> Result<(), DomainError> {
        if !self.installed {
            return Err(DomainError::Unavailable("samba"));
        }
        self.passwords
            .lock()
            .unwrap()
            .push(format!("{user}:{}", password.expose()));
        Ok(())
    }
}

/// Knows `lucas` and `ana`.
struct Users;

#[async_trait]
impl UserRepository for Users {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(matches!(username.as_str(), "lucas" | "ana").then(|| Credentials {
            user: User {
                id: 1,
                username: username.clone(),
                role: lar_domain::auth::Role::Admin,
            },
            password_hash: String::new(),
        }))
    }
}

fn state_with(samba: Arc<Samba>) -> SharesState {
    let coordinator = SharesCoordinator::new(
        Arc::new(Store::default()),
        Arc::new(Folders),
        samba.clone(),
        samba.clone(),
    );
    let users: Arc<dyn UserRepository> = Arc::new(Users);
    SharesState {
        list: ListShares::new(coordinator.clone()),
        create: CreateShare::new(coordinator.clone(), users.clone()),
        update: UpdateShare::new(coordinator.clone(), users.clone()),
        delete: DeleteShare::new(coordinator.clone()),
        set_password: SetSmbPassword::new(coordinator.clone(), users.clone(), samba),
        get_time_machine: GetTimeMachine::new(coordinator.clone()),
        set_time_machine: SetTimeMachine::new(coordinator.clone(), users),
        setup: SetUpSamba::new(coordinator),
    }
}

fn app_with(samba: Arc<Samba>) -> axum::Router {
    axum::Router::new().nest("/api/v1/shares", shares::routes(state_with(samba)))
}

fn app() -> axum::Router {
    app_with(Arc::new(Samba::default()))
}

// ---- helpers ----------------------------------------------------------------

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value, String) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        text,
    )
}

async fn create(app: &axum::Router, body: Value) -> (StatusCode, Value) {
    let (status, json, _) = send(app, "POST", "/api/v1/shares", Some(body)).await;
    (status, json)
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn lists_shares_and_samba_status() {
    let app = app();
    let (status, json, _) = send(&app, "GET", "/api/v1/shares", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        json!({
            "shares": [],
            "status": {
                "installed": false,
                "running": false,
                "needsInclude": false,
                "configPath": "/etc/samba/lar.conf"
            }
        })
    );
}

#[tokio::test]
async fn creates_a_share_even_without_samba() {
    let app = app();
    let (status, json) = create(
        &app,
        json!({ "name": " Media ", "path": "Media/", "users": ["lucas", "ana", "lucas"] }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        json,
        json!({
            "id": 1,
            "name": "Media",
            "path": "Media",
            "readOnly": false,
            "guestAccess": false,
            "users": ["lucas", "ana"]
        })
    );
    let (_, list, _) = send(&app, "GET", "/api/v1/shares", None).await;
    assert_eq!(list["shares"][0]["name"], "Media");
}

#[tokio::test]
async fn refuses_bad_input() {
    let app = app();
    for (body, code) in [
        (
            json!({ "name": "global", "path": "x", "users": ["lucas"] }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "a]b", "path": "x", "users": ["lucas"] }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "A", "path": "../etc", "users": ["lucas"] }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "A", "path": "/etc", "users": ["lucas"] }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "A", "path": "x\n[evil]", "users": ["lucas"] }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "A", "path": "%U", "users": ["lucas"] }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "A", "path": "missing", "users": ["lucas"] }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "name": "A", "path": "x", "users": ["ghost"] }),
            StatusCode::BAD_REQUEST,
        ),
        (json!({ "name": "A", "path": "x" }), StatusCode::BAD_REQUEST),
    ] {
        let (status, json) = create(&app, body.clone()).await;
        assert_eq!(status, code, "{body}");
        assert_eq!(json["code"], "invalid", "{body}");
    }
    let (status, json) = create(&app, json!({ "name": "Open", "path": "x", "guestAccess": true })).await;
    assert_eq!(status, StatusCode::CREATED, "guests alone are fine");
    assert_eq!(json["readOnly"], false);
    let (status, json) = create(&app, json!({ "name": "OPEN", "path": "y", "guestAccess": true })).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["code"], "conflict");
}

#[tokio::test]
async fn updates_and_deletes() {
    let app = app();
    create(
        &app,
        json!({ "name": "Media", "path": "Media", "users": ["lucas"] }),
    )
    .await;
    let (status, json, _) = send(
        &app,
        "PATCH",
        "/api/v1/shares/1",
        Some(json!({ "readOnly": true, "users": ["ana"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["readOnly"], true);
    assert_eq!(json["users"], json!(["ana"]));
    assert_eq!(json["name"], "Media");

    let (status, _, _) = send(&app, "PATCH", "/api/v1/shares/9", Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = send(&app, "PATCH", "/api/v1/shares/1", Some(json!({ "users": [] }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = send(&app, "DELETE", "/api/v1/shares/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = send(&app, "DELETE", "/api/v1/shares/1", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sets_share_passwords_without_echoing_them() {
    let samba = Arc::new(Samba {
        installed: true,
        ..Samba::default()
    });
    let app = app_with(samba.clone());
    let uri = "/api/v1/shares/users/lucas/password";
    let (status, _, text) = send(&app, "PUT", uri, Some(json!({ "password": "s3cret-pass" }))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(text.is_empty());
    assert_eq!(*samba.passwords.lock().unwrap(), ["lucas:s3cret-pass"]);

    let (status, _, text) = send(&app, "PUT", uri, Some(json!({ "password": "short" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!text.contains("short"));
    let (status, _, _) = send(
        &app,
        "PUT",
        "/api/v1/shares/users/ghost/password",
        Some(json!({ "password": "s3cret-pass" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn password_without_samba_is_unavailable() {
    let (status, json, _) = send(
        &app(),
        "PUT",
        "/api/v1/shares/users/lucas/password",
        Some(json!({ "password": "s3cret-pass" })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
}

#[tokio::test]
async fn time_machine_round_trip() {
    let samba = Arc::new(Samba {
        installed: true,
        ..Samba::default()
    });
    let app = app_with(samba.clone());
    let uri = "/api/v1/shares/time-machine";
    let (status, json, _) = send(&app, "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        json!({ "enabled": false, "name": "Time Machine", "path": "TimeMachine", "quotaGb": null, "users": [] })
    );

    let body =
        json!({ "enabled": true, "name": "Backups", "path": "TM", "quotaGb": 500, "users": ["lucas"] });
    let (status, json, _) = send(&app, "PUT", uri, Some(body.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json, body);
    let file = samba.files.lock().unwrap().last().cloned().unwrap();
    assert!(file.contains("[Backups]") && file.contains("fruit:time machine max size = 500G"));

    for bad in [
        json!({ "enabled": true, "name": "Backups", "path": "TM", "users": [] }),
        json!({ "enabled": false, "name": "Backups", "path": "TM", "quotaGb": 0 }),
        json!({ "enabled": true, "name": "Backups", "path": "missing", "users": ["lucas"] }),
    ] {
        let (status, _, _) = send(&app, "PUT", uri, Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_creates_all_land_in_the_file() {
    let samba = Arc::new(Samba {
        installed: true,
        ..Samba::default()
    });
    let app = app_with(samba.clone());
    let mut tasks = Vec::new();
    for i in 0..10 {
        let app = app.clone();
        tasks.push(tokio::spawn(async move {
            create(
                &app,
                json!({ "name": format!("S{i}"), "path": "x", "users": ["lucas"] }),
            )
            .await
            .0
        }));
    }
    for t in tasks {
        assert_eq!(t.await.unwrap(), StatusCode::CREATED);
    }
    let file = samba.files.lock().unwrap().last().cloned().unwrap();
    for i in 0..10 {
        assert!(file.contains(&format!("[S{i}]")), "{file}");
    }
}

#[tokio::test]
async fn setup_adds_the_include_and_the_status_follows() {
    let app = app_with(Arc::new(Samba::installed()));
    let (_, before, _) = send(&app, "GET", "/api/v1/shares", None).await;
    assert_eq!(before["status"]["needsInclude"], true);
    let (status, json, _) = send(&app, "POST", "/api/v1/shares/setup", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json, json!({ "changed": true, "reloaded": true }));
    let (_, after, _) = send(&app, "GET", "/api/v1/shares", None).await;
    assert_eq!(after["status"]["needsInclude"], false);
    let (_, again, _) = send(&app, "POST", "/api/v1/shares/setup", None).await;
    assert_eq!(again, json!({ "changed": false, "reloaded": true }));
}

#[tokio::test]
async fn setup_failures_have_their_own_codes() {
    for (fails, code, name) in [
        ("missing", StatusCode::NOT_FOUND, "not_found"),
        ("refused", StatusCode::BAD_REQUEST, "invalid"),
        ("no-testparm", StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
    ] {
        let app = app_with(Arc::new(Samba {
            setup_fails: Some(fails),
            ..Samba::installed()
        }));
        let (status, json, _) = send(&app, "POST", "/api/v1/shares/setup", None).await;
        assert_eq!(status, code, "{fails}");
        assert_eq!(json["code"], name, "{fails}");
        let (_, list, _) = send(&app, "GET", "/api/v1/shares", None).await;
        assert_eq!(list["status"]["needsInclude"], true, "{fails}");
    }
    let (status, json, _) = send(&app(), "POST", "/api/v1/shares/setup", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "no Samba at all");
    assert_eq!(json["code"], "unavailable");
}

#[tokio::test]
async fn setup_reports_a_samba_that_would_not_reload() {
    let app = app_with(Arc::new(Samba {
        stuck: true,
        ..Samba::installed()
    }));
    let (status, json, _) = send(&app, "POST", "/api/v1/shares/setup", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json, json!({ "changed": true, "reloaded": false }));
}

#[tokio::test]
async fn setup_is_refused_in_trial_mode_and_changes_nothing() {
    let samba = Arc::new(Samba::installed());
    let app = trial::guard(app_with(samba.clone()));
    let (status, json, _) = send(&app, "POST", "/api/v1/shares/setup", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["code"], "trial_mode");
    assert!(!samba.included.load(Ordering::SeqCst));
    assert!(samba.files.lock().unwrap().is_empty());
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
    let app = protect(app(), auth);
    for (method, uri) in [
        ("GET", "/api/v1/shares"),
        ("POST", "/api/v1/shares"),
        ("PATCH", "/api/v1/shares/1"),
        ("DELETE", "/api/v1/shares/1"),
        ("PUT", "/api/v1/shares/users/lucas/password"),
        ("GET", "/api/v1/shares/time-machine"),
        ("PUT", "/api/v1/shares/time-machine"),
        ("POST", "/api/v1/shares/setup"),
    ] {
        let (status, json, _) = send(&app, method, uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(json["code"], "unauthorized");
    }
}
