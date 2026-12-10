#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use bytes::Bytes;
use futures_util::{StreamExt, stream};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::protect;
use lar_api::settings::{self, SettingsState};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::settings::{GetSettings, GetWallpaper, UpdateSettings, UploadWallpaper};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::files::ByteStream;
use lar_domain::settings::{
    MAX_WALLPAPER_BYTES, Settings, SettingsPatch, SettingsStore, SystemTimezone, Timezone, WallpaperStore,
};
use serde_json::{Value, json};
use tower::ServiceExt;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR rest of the image";

// ---- fake ports -------------------------------------------------------------

#[derive(Default)]
struct Store(Mutex<Settings>);

#[async_trait]
impl SettingsStore for Store {
    async fn load(&self) -> Result<Settings, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, patch: &SettingsPatch) -> Result<Settings, DomainError> {
        let mut s = self.0.lock().unwrap();
        patch.clone().apply_to(&mut s);
        Ok(s.clone())
    }
}

#[derive(Default)]
struct Wallpapers(Mutex<Option<Vec<u8>>>);

#[async_trait]
impl WallpaperStore for Wallpapers {
    async fn save(&self, mut body: ByteStream) -> Result<(), DomainError> {
        let mut all = Vec::new();
        while let Some(chunk) = body.next().await {
            all.extend_from_slice(&chunk.map_err(|e| DomainError::external("upload", e))?);
        }
        *self.0.lock().unwrap() = Some(all);
        Ok(())
    }
    async fn open(&self) -> Result<ByteStream, DomainError> {
        let bytes = self.0.lock().unwrap().clone();
        let bytes = bytes.ok_or_else(|| DomainError::NotFound("custom wallpaper".into()))?;
        Ok(ByteStream::new(stream::iter([Ok(Bytes::from(bytes))])))
    }
    async fn exists(&self) -> Result<bool, DomainError> {
        Ok(self.0.lock().unwrap().is_some())
    }
}

struct Zones;

#[async_trait]
impl SystemTimezone for Zones {
    async fn exists(&self, zone: &Timezone) -> Result<bool, DomainError> {
        Ok(matches!(
            zone.as_str(),
            "UTC" | "America/Sao_Paulo" | "Asia/Tokyo"
        ))
    }
    async fn apply(&self, _zone: &Timezone) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("timedatectl"))
    }
    async fn current(&self) -> Result<Option<Timezone>, DomainError> {
        Ok(Some(Timezone::parse("America/Sao_Paulo").unwrap()))
    }
}

fn state() -> SettingsState {
    let store = Arc::new(Store::default());
    let wallpapers = Arc::new(Wallpapers::default());
    SettingsState {
        get: GetSettings::new(store.clone()),
        update: UpdateSettings::new(store.clone(), wallpapers.clone(), Arc::new(Zones)),
        upload_wallpaper: UploadWallpaper::new(wallpapers.clone(), store.clone()),
        get_wallpaper: GetWallpaper::new(store, wallpapers),
    }
}

fn app() -> axum::Router {
    axum::Router::new().nest("/api/v1/settings", settings::routes(state()))
}

/// The settings routes as wired in trial mode (`LAR_TRIAL`): the zone is locked.
fn trial_app() -> axum::Router {
    let mut state = state();
    state.update = state.update.lock_timezone();
    axum::Router::new().nest("/api/v1/settings", settings::routes(state))
}

// ---- helpers ----------------------------------------------------------------

struct Reply {
    status: StatusCode,
    content_type: Option<String>,
    nosniff: bool,
    bytes: Bytes,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap()
    }
}

async fn call(app: &axum::Router, request: Request<Body>) -> Reply {
    let response = app.clone().oneshot(request).await.unwrap();
    let header = |name| {
        response
            .headers()
            .get(name)
            .map(|v: &header::HeaderValue| v.to_str().unwrap().to_owned())
    };
    let content_type = header(header::CONTENT_TYPE);
    let nosniff = header(header::X_CONTENT_TYPE_OPTIONS).as_deref() == Some("nosniff");
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        content_type,
        nosniff,
        bytes,
    }
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

fn patch(body: Value) -> Request<Body> {
    Request::patch("/api/v1/settings")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn put_wallpaper(body: Body) -> Request<Body> {
    Request::put("/api/v1/settings/wallpaper").body(body).unwrap()
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn get_returns_the_defaults() {
    let reply = call(&app(), get("/api/v1/settings")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.json(),
        json!({
            "name": "LarOS",
            "language": "pt-BR",
            "theme": "auto",
            "accent": "blue",
            "wallpaper": { "kind": "builtin", "id": "default" },
            "timezone": "UTC",
            "updateChannel": "stable",
            "autoInstallUpdates": false,
            "reduceTransparency": false,
            "dockMagnification": true,
        })
    );
}

#[tokio::test]
async fn patch_changes_only_the_fields_sent() {
    let app = app();
    let reply = call(
        &app,
        patch(json!({
            "name": "  Casa  ",
            "theme": "dark",
            "accent": "green",
            "timezone": "America/Sao_Paulo",
            "updateChannel": "beta",
            "autoInstallUpdates": true,
            "wallpaper": { "kind": "builtin", "id": "dunes" },
            "reduceTransparency": true,
        })),
    )
    .await;
    // The zone cannot be applied to this "machine"; the change is still saved.
    assert_eq!(reply.status, StatusCode::OK);
    let body = reply.json();
    assert_eq!(body["name"], "Casa");
    assert_eq!(body["theme"], "dark");
    assert_eq!(body["accent"], "green");
    assert_eq!(body["timezone"], "America/Sao_Paulo");
    assert_eq!(body["updateChannel"], "beta");
    assert_eq!(body["autoInstallUpdates"], true);
    assert_eq!(body["wallpaper"], json!({ "kind": "builtin", "id": "dunes" }));
    assert_eq!(body["reduceTransparency"], true);
    assert_eq!(body["language"], "pt-BR");
    assert_eq!(body["dockMagnification"], true);

    let again = call(&app, get("/api/v1/settings")).await;
    assert_eq!(again.json(), body);
}

#[tokio::test]
async fn invalid_values_save_nothing() {
    let app = app();
    for bad in [
        json!({ "theme": "sepia" }),
        json!({ "language": "es" }),
        json!({ "accent": "cyan" }),
        json!({ "updateChannel": "nightly" }),
        json!({ "name": "" }),
        json!({ "name": "x".repeat(64) }),
        json!({ "timezone": "../../etc/shadow" }),
        json!({ "timezone": "Mars/Olympus" }),
        json!({ "wallpaper": { "kind": "builtin", "id": "../x" } }),
        json!({ "wallpaper": { "kind": "custom" } }),
        // One bad field among good ones still saves nothing.
        json!({ "name": "Casa", "theme": "dark", "accent": "cyan" }),
    ] {
        let reply = call(&app, patch(bad.clone())).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(reply.json()["code"], "invalid", "{bad}");
    }
    let now = call(&app, get("/api/v1/settings")).await.json();
    assert_eq!(now["name"], "LarOS");
    assert_eq!(now["theme"], "auto");
}

#[tokio::test]
async fn malformed_json_is_refused() {
    let app = app();
    let reply = call(&app, patch(json!({ "reduceTransparency": "yes" }))).await;
    assert!(reply.status.is_client_error(), "{}", reply.status);
}

#[tokio::test]
async fn uploaded_wallpaper_is_selected_and_served() {
    let app = app();
    let none = call(&app, get("/api/v1/settings/wallpaper")).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    assert_eq!(none.json()["code"], "not_found");

    let chunks = stream::iter([PNG[..5].to_vec(), PNG[5..].to_vec()]).map(Ok::<_, std::io::Error>);
    let reply = call(&app, put_wallpaper(Body::from_stream(chunks))).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["wallpaper"], json!({ "kind": "custom" }));

    let image = call(&app, get("/api/v1/settings/wallpaper")).await;
    assert_eq!(image.status, StatusCode::OK);
    assert_eq!(image.content_type.as_deref(), Some("image/png"));
    assert!(image.nosniff);
    assert_eq!(&image.bytes[..], PNG);

    // Back to a built-in one: the image is no longer served, but can be chosen again.
    let builtin = call(
        &app,
        patch(json!({ "wallpaper": { "kind": "builtin", "id": "default" } })),
    )
    .await;
    assert_eq!(builtin.status, StatusCode::OK);
    let gone = call(&app, get("/api/v1/settings/wallpaper")).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    let custom = call(&app, patch(json!({ "wallpaper": { "kind": "custom" } }))).await;
    assert_eq!(custom.status, StatusCode::OK);
    assert_eq!(
        call(&app, get("/api/v1/settings/wallpaper")).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn upload_refuses_what_is_not_an_image() {
    let app = app();
    for bad in [&b"<svg onload=alert(1)>"[..], b"", b"GIF89a......"] {
        let reply = call(&app, put_wallpaper(Body::from(bad.to_vec()))).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.json()["code"], "invalid");
    }
    let now = call(&app, get("/api/v1/settings")).await.json();
    assert_eq!(now["wallpaper"]["kind"], "builtin");
}

#[tokio::test]
async fn upload_with_a_declared_length_over_the_limit_is_413() {
    let request = Request::put("/api/v1/settings/wallpaper")
        .header(header::CONTENT_LENGTH, MAX_WALLPAPER_BYTES + 1)
        .body(Body::from(PNG))
        .unwrap();
    let reply = call(&app(), request).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn streamed_upload_over_the_limit_is_cut_and_refused() {
    let app = app();
    let mib = Bytes::from(vec![0u8; 1024 * 1024]);
    let head = stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(PNG))]);
    let rest = stream::iter((0..21).map(move |_| Ok::<_, std::io::Error>(mib.clone())));
    let reply = call(&app, put_wallpaper(Body::from_stream(head.chain(rest)))).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.json()["code"], "invalid");
    assert!(reply.json()["error"].as_str().unwrap().contains("20 MB"));
    let now = call(&app, get("/api/v1/settings")).await.json();
    assert_eq!(now["wallpaper"]["kind"], "builtin");
}

// ---- session ----------------------------------------------------------------

/// Auth ports where nobody is signed in.
struct Nobody;

impl Clock for Nobody {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
    }
}
impl TokenSource for Nobody {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([7; 32]))
    }
}
#[async_trait]
impl PasswordHasher for Nobody {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}
#[async_trait]
impl UserRepository for Nobody {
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
impl SessionStore for Nobody {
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

#[tokio::test]
async fn trial_mode_refuses_a_zone_change_and_saves_nothing() {
    let app = trial_app();
    let reply = call(&app, patch(json!({ "theme": "dark", "timezone": "Asia/Tokyo" }))).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.json()["code"], "trial_mode");
    let current = call(&app, get("/api/v1/settings")).await.json();
    assert_eq!(current["timezone"], "UTC");
    assert_ne!(current["theme"], "dark");
}

#[tokio::test]
async fn trial_mode_still_saves_other_fields_and_the_same_zone() {
    let app = trial_app();
    let reply = call(&app, patch(json!({ "theme": "dark", "timezone": "UTC" }))).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["theme"], "dark");
    let reply = call(&app, patch(json!({ "accent": "green" }))).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["accent"], "green");
}

#[tokio::test]
async fn trial_mode_saves_the_zone_the_machine_runs_on() {
    let app = trial_app();
    let reply = call(
        &app,
        patch(json!({ "name": "LarOS", "timezone": "America/Sao_Paulo" })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["timezone"], "America/Sao_Paulo");
    assert_eq!(reply.json()["name"], "LarOS");
}

#[tokio::test]
async fn every_route_needs_a_session() {
    let n = Arc::new(Nobody);
    let authenticate = Authenticate::new(n.clone(), n.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(n.clone(), authenticate.clone()),
        setup: SetupAdmin::new(n.clone(), n.clone(), n.clone(), n.clone(), n.clone()),
        login: Login::new(n.clone(), n.clone(), n.clone(), n.clone(), n.clone()),
        logout: Logout::new(n),
        authenticate,
    };
    let app = protect(
        axum::Router::new().nest("/api/v1/settings", settings::routes(state())),
        auth,
    );
    let forged = |r: Request<Body>| {
        let (mut parts, body) = r.into_parts();
        parts
            .headers
            .insert(header::COOKIE, "lar_session=AAAA".parse().unwrap());
        Request::from_parts(parts, body)
    };
    for request in [
        get("/api/v1/settings"),
        patch(json!({ "theme": "dark" })),
        put_wallpaper(Body::from(PNG)),
        get("/api/v1/settings/wallpaper"),
        forged(get("/api/v1/settings")),
        forged(put_wallpaper(Body::from(PNG))),
    ] {
        let reply = call(&app, request).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
        assert_eq!(reply.json()["code"], "unauthorized");
    }
}
