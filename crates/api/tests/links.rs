#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::links::{self, LinksState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::links::{AddLink, LinkIconImage, ListLinks, MAX_LINKS, RemoveLink, UpdateLink};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::links::{IconFetcher, IconImage, Link, LinkStore, LinkUrl, NewLink};
use serde_json::{Value, json};
use tower::ServiceExt;

/// Links in memory, ids from 1.
#[derive(Default)]
struct Links(Mutex<Vec<Link>>);

#[async_trait]
impl LinkStore for Links {
    async fn list(&self) -> Result<Vec<Link>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn add(&self, link: &NewLink) -> Result<Link, DomainError> {
        let mut all = self.0.lock().unwrap();
        let saved = Link {
            id: i64::try_from(all.len()).unwrap() + 1,
            title: link.title.clone(),
            url: link.url.clone(),
            icon: link.icon.clone(),
            created_at: SystemTime::UNIX_EPOCH,
        };
        all.push(saved.clone());
        Ok(saved)
    }
    async fn update(&self, id: i64, link: &NewLink) -> Result<Link, DomainError> {
        let mut all = self.0.lock().unwrap();
        let saved = all
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or_else(|| DomainError::NotFound("link".into()))?;
        saved.title = link.title.clone();
        saved.url = link.url.clone();
        saved.icon = link.icon.clone();
        Ok(saved.clone())
    }
    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|l| l.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound("link".into()));
        }
        Ok(())
    }
}

/// Every site has the same tiny GIF; a host named `offline` can't be reached.
struct Icons;

#[async_trait]
impl IconFetcher for Icons {
    async fn site_icon(&self, page: &LinkUrl) -> Result<IconImage, DomainError> {
        if page.as_str().contains("offline") {
            return Err(DomainError::Unavailable("the site could not be reached"));
        }
        Ok(IconImage::from_bytes(b"GIF89a".to_vec()).unwrap())
    }
    async fn image(&self, _: &LinkUrl) -> Result<IconImage, DomainError> {
        Ok(IconImage::from_bytes(b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec()).unwrap())
    }
}

fn state() -> LinksState {
    let store = Arc::new(Links::default());
    LinksState {
        list: ListLinks::new(store.clone()),
        add: AddLink::new(store.clone()),
        update: UpdateLink::new(store.clone()),
        remove: RemoveLink::new(store.clone()),
        icon: LinkIconImage::new(store, Arc::new(Icons)),
    }
}

fn app(state: LinksState) -> axum::Router {
    axum::Router::new().nest("/api/v1/links", links::routes(state))
}

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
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
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn adds_lists_updates_and_removes() {
    let app = app(state());
    let (status, json) = send(
        &app,
        "POST",
        "/api/v1/links",
        Some(json!({ "title": " Router ", "url": "HTTP://192.168.1.1/admin" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(json["title"], "Router");
    assert_eq!(json["url"], "http://192.168.1.1/admin");
    assert_eq!(json["createdAt"], "1970-01-01T00:00:00Z");
    let id = json["id"].as_i64().unwrap();

    let (status, json) = send(
        &app,
        "PUT",
        &format!("/api/v1/links/{id}"),
        Some(json!({ "title": "Modem", "url": "https://modem.local" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["title"], "Modem");

    let (_, json) = send(&app, "GET", "/api/v1/links", None).await;
    assert_eq!(json.as_array().unwrap().len(), 1);
    assert_eq!(json[0]["url"], "https://modem.local");

    let (status, _) = send(&app, "DELETE", &format!("/api/v1/links/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, json) = send(&app, "DELETE", &format!("/api/v1/links/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["code"], "not_found");
}

#[tokio::test]
async fn refuses_unsafe_or_empty_links() {
    let app = app(state());
    for bad in [
        json!({ "title": "x", "url": "javascript:alert(1)" }),
        json!({ "title": "x", "url": "file:///etc/passwd" }),
        json!({ "title": "x", "url": "https://user:pass@host" }),
        json!({ "title": "  ", "url": "https://host" }),
    ] {
        let (status, json) = send(&app, "POST", "/api/v1/links", Some(bad.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(json["code"], "invalid");
    }
    let (status, _) = send(
        &app,
        "PUT",
        "/api/v1/links/9",
        Some(json!({ "title": "x", "url": "https://host" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, json) = send(&app, "GET", "/api/v1/links", None).await;
    assert_eq!(json, json!([]));
}

#[tokio::test]
async fn a_full_list_is_a_conflict() {
    let app = app(state());
    let link = json!({ "title": "x", "url": "https://host" });
    for _ in 0..MAX_LINKS {
        let (status, _) = send(&app, "POST", "/api/v1/links", Some(link.clone())).await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (status, json) = send(&app, "POST", "/api/v1/links", Some(link)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["code"], "conflict");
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
    let link = Some(json!({ "title": "x", "url": "https://host" }));
    for (method, uri, body) in [
        ("GET", "/api/v1/links", None),
        ("POST", "/api/v1/links", link.clone()),
        ("PUT", "/api/v1/links/1", link),
        ("DELETE", "/api/v1/links/1", None),
    ] {
        let (status, json) = send(&app, method, uri, body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(json["code"], "unauthorized");
    }
}

async fn raw(app: &axum::Router, uri: &str) -> axum::response::Response {
    app.clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn serves_the_chosen_icon_as_a_cached_sandboxed_image() {
    let app = app(state());
    let (_, site) = send(
        &app,
        "POST",
        "/api/v1/links",
        Some(json!({ "title": "Router", "url": "http://192.168.1.1" })),
    )
    .await;
    assert_eq!(site["icon"], "favicon", "the site's icon is the default");
    let res = raw(&app, &format!("/api/v1/links/{}/icon", site["id"])).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CONTENT_TYPE], "image/gif");
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, max-age=86400");

    let logo = json!({ "title": "Logo", "url": "https://a.example", "icon": "image", "iconUrl": "https://cdn.example/l.svg" });
    let (_, logo) = send(&app, "POST", "/api/v1/links", Some(logo)).await;
    assert_eq!(logo["iconUrl"], "https://cdn.example/l.svg");
    let res = raw(&app, &format!("/api/v1/links/{}/icon", logo["id"])).await;
    assert_eq!(res.headers()[header::CONTENT_TYPE], "image/svg+xml");
    assert!(
        res.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("sandbox")
    );

    let (_, plain) = send(
        &app,
        "POST",
        "/api/v1/links",
        Some(json!({ "title": "P", "url": "https://p.example", "icon": "glyph" })),
    )
    .await;
    assert_eq!(
        raw(&app, &format!("/api/v1/links/{}/icon", plain["id"]))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn previews_before_saving_and_refuses_bad_input() {
    let app = app(state());
    assert_eq!(
        raw(&app, "/api/v1/links/icon-preview?url=https%3A%2F%2Fa.example")
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        raw(
            &app,
            "/api/v1/links/icon-preview?url=https%3A%2F%2Foffline.example"
        )
        .await
        .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        raw(
            &app,
            "/api/v1/links/icon-preview?url=file%3A%2F%2F%2Fetc%2Fpasswd"
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        raw(
            &app,
            "/api/v1/links/icon-preview?url=https%3A%2F%2Fa.example&icon=image"
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/links",
        Some(json!({ "title": "x", "url": "https://a.example", "icon": "emoji" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
