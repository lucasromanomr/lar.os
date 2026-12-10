#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::imports::{self, ImportsState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::imports::{
    CancelImport, ImportCancels, ImportDeps, ListImports, RunImport, SubmitImport, WatchImport,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::files::RelativePath;
use lar_domain::imports::{
    CancelSignal, CopyOp, ImportFiles, ImportJob, ImportJobId, ImportJobStore, ImportMode, ImportProgress,
    ImportProgressHub, ImportQueue, ImportRequest, JobStatus, JobStream, SourceFile, Transfer,
};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    }
}

#[derive(Default)]
struct Store(Mutex<Vec<ImportJob>>);

#[async_trait]
impl ImportJobStore for Store {
    async fn insert(&self, request: &ImportRequest, now: SystemTime) -> Result<ImportJob, DomainError> {
        let mut jobs = self.0.lock().unwrap();
        let job = ImportJob {
            id: jobs.len() as i64 + 1,
            request: request.clone(),
            status: JobStatus::Queued,
            progress: ImportProgress::default(),
            created_at: now,
            started_at: None,
            finished_at: None,
        };
        jobs.push(job.clone());
        Ok(job)
    }
    async fn save(&self, job: &ImportJob) -> Result<(), DomainError> {
        let mut jobs = self.0.lock().unwrap();
        *jobs.iter_mut().find(|j| j.id == job.id).unwrap() = job.clone();
        Ok(())
    }
    async fn get(&self, id: ImportJobId) -> Result<Option<ImportJob>, DomainError> {
        Ok(self.0.lock().unwrap().iter().find(|j| j.id == id).cloned())
    }
    async fn list(&self) -> Result<Vec<ImportJob>, DomainError> {
        Ok(self.0.lock().unwrap().iter().rev().cloned().collect())
    }
    async fn fail_unfinished(&self, _: SystemTime) -> Result<u64, DomainError> {
        Ok(0)
    }
}

#[derive(Default)]
struct Hub(Mutex<HashMap<ImportJobId, ImportJob>>);

impl ImportProgressHub for Hub {
    fn publish(&self, job: &ImportJob) {
        self.0.lock().unwrap().insert(job.id, job.clone());
    }
    fn track(&self, job: &ImportJob) {
        self.0
            .lock()
            .unwrap()
            .entry(job.id)
            .or_insert_with(|| job.clone());
    }
    fn latest(&self, id: ImportJobId) -> Option<ImportJob> {
        self.0.lock().unwrap().get(&id).cloned()
    }
    fn watch(&self, _: ImportJobId) -> Option<JobStream> {
        None
    }
    fn finish(&self, id: ImportJobId) {
        self.0.lock().unwrap().remove(&id);
    }
}

struct Queue;
impl ImportQueue for Queue {
    fn enqueue(&self, _: ImportJobId) -> Result<(), DomainError> {
        Ok(())
    }
}

/// Folders named `missing...` do not exist; the source holds one photo.
struct Files;

#[async_trait]
impl ImportFiles for Files {
    async fn check(&self, source: &RelativePath, destination: &RelativePath) -> Result<(), DomainError> {
        for p in [source, destination] {
            if p.as_str().starts_with("missing") {
                return Err(DomainError::NotFound(p.to_string()));
            }
        }
        Ok(())
    }
    async fn scan(
        &self,
        source: &RelativePath,
        _: bool,
        _: &CancelSignal,
    ) -> Result<Vec<SourceFile>, DomainError> {
        Ok(vec![SourceFile {
            path: RelativePath::parse(&format!("{source}/a.jpg")).unwrap(),
            size: 4,
            modified: SystemTime::UNIX_EPOCH,
            taken: None,
        }])
    }
    async fn size_of(&self, _: &RelativePath) -> Result<Option<u64>, DomainError> {
        Ok(None)
    }
    async fn same_content(&self, _: &RelativePath, _: &RelativePath) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn transfer(
        &self,
        op: &CopyOp,
        _: ImportMode,
        _: &CancelSignal,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<Transfer, DomainError> {
        progress(op.size);
        Ok(Transfer::Done)
    }
}

fn deps() -> ImportDeps {
    ImportDeps {
        store: Arc::new(Store::default()),
        files: Arc::new(Files),
        hub: Arc::new(Hub::default()),
        queue: Arc::new(Queue),
        cancels: ImportCancels::default(),
        clock: Arc::new(Fixed),
    }
}

fn state(deps: &ImportDeps) -> ImportsState {
    ImportsState {
        submit: SubmitImport::new(deps.clone()),
        list: ListImports::new(deps.clone()),
        cancel: CancelImport::new(deps.clone()),
        watch: WatchImport::new(deps.clone()),
    }
}

fn app(state: ImportsState) -> axum::Router {
    axum::Router::new().nest("/api/v1/imports", imports::routes(state))
}

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, String) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(json) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn body(source: &str, destination: &str) -> serde_json::Value {
    serde_json::json!({
        "source": source, "destination": destination,
        "mode": "copy", "filter": "media", "organize": "by-date"
    })
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn submit_list_run_and_follow() {
    let deps = deps();
    let app = app(state(&deps));
    let (status, text) = send(
        &app,
        "POST",
        "/api/v1/imports",
        Some(body("Volumes/Card", "Photos")),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let job = json(&text);
    assert_eq!(job["status"], "queued");
    assert_eq!(job["organize"], "by-date");
    assert_eq!(job["skipDuplicates"], true);

    let (_, text) = send(&app, "GET", "/api/v1/imports", None).await;
    assert_eq!(json(&text)[0]["source"], "Volumes/Card");

    RunImport::new(deps.clone()).execute(1).await;
    let (_, text) = send(&app, "GET", "/api/v1/imports", None).await;
    let listed = json(&text);
    assert_eq!(listed[0]["status"], "done");
    assert_eq!(listed[0]["filesDone"], 1);
    assert_eq!(listed[0]["bytesDone"], 4);

    let (status, text) = send(&app, "GET", "/api/v1/imports/1/events", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(text.starts_with("event: job\ndata: {"), "{text}");
    assert!(text.contains("\"status\":\"done\""));
    let (status, _) = send(&app, "GET", "/api/v1/imports/9/events", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn bad_requests_are_refused() {
    let app = app(state(&deps()));
    let cases = [
        (body("Volumes/Card", "Volumes/Card/DCIM"), StatusCode::BAD_REQUEST),
        (body("../etc", "Photos"), StatusCode::BAD_REQUEST),
        (body("", "Photos"), StatusCode::BAD_REQUEST),
        (body("missing", "Photos"), StatusCode::NOT_FOUND),
        (
            serde_json::json!({ "source": "a", "destination": "b", "mode": "zip", "filter": "all", "organize": "none" }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ];
    for (b, expected) in cases {
        let (status, _) = send(&app, "POST", "/api/v1/imports", Some(b.clone())).await;
        assert_eq!(status, expected, "{b}");
    }
}

#[tokio::test]
async fn cancel_queued_finished_and_unknown() {
    let deps = deps();
    let app = app(state(&deps));
    send(
        &app,
        "POST",
        "/api/v1/imports",
        Some(body("Volumes/Card", "Photos")),
    )
    .await;
    assert_eq!(
        send(&app, "POST", "/api/v1/imports/1/cancel", None).await.0,
        StatusCode::ACCEPTED
    );
    RunImport::new(deps.clone()).execute(1).await;
    let (_, text) = send(&app, "GET", "/api/v1/imports", None).await;
    assert_eq!(json(&text)[0]["status"], "cancelled");
    assert_eq!(
        send(&app, "POST", "/api/v1/imports/1/cancel", None).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        send(&app, "POST", "/api/v1/imports/7/cancel", None).await.0,
        StatusCode::NOT_FOUND
    );
}

// ---- session ------------------------------------------------------------------

struct NoOne;

#[async_trait]
impl UserRepository for NoOne {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("x".into()))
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

impl TokenSource for NoOne {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([1; 32]))
    }
}

#[tokio::test]
async fn needs_a_session() {
    let no = Arc::new(NoOne);
    let authenticate = Authenticate::new(no.clone(), Arc::new(Fixed));
    let auth = AuthState {
        status: GetAuthStatus::new(no.clone(), authenticate.clone()),
        setup: SetupAdmin::new(no.clone(), no.clone(), no.clone(), Arc::new(Fixed), no.clone()),
        login: Login::new(no.clone(), no.clone(), no.clone(), Arc::new(Fixed), no.clone()),
        logout: Logout::new(no),
        authenticate,
    };
    let app = protect(app(state(&deps())), auth);
    for (method, uri) in [
        ("GET", "/api/v1/imports"),
        ("POST", "/api/v1/imports"),
        ("POST", "/api/v1/imports/1/cancel"),
        ("GET", "/api/v1/imports/1/events"),
    ] {
        assert_eq!(
            send(&app, method, uri, None).await.0,
            StatusCode::UNAUTHORIZED,
            "{method} {uri}"
        );
    }
}
