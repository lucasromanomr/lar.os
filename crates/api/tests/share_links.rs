#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode, header};
use bytes::Bytes;
use futures_util::stream;
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::protect;
use lar_api::share_links::{self, ShareLinksState};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::share_links::{
    CreateShareLink, DeleteShareLink, DownloadShared, ListShareLinks, ListSharedFolder, OpenShare,
    ShareAccess, UnlockShare,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::files::{ByteRange, ByteStream, Download, Entry, EntryKind, RelativePath};
use lar_domain::share_links::{
    ShareContent, ShareLink, ShareLinkDraft, ShareLinkId, ShareLinkRepository, ShareToken,
};
use tower::ServiceExt;

const CONTENT: &str = "hello world";

// ---- fake ports -------------------------------------------------------------

struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    }
}

#[derive(Default)]
struct Tokens(Mutex<u8>);
impl TokenSource for Tokens {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

struct Plain;
#[async_trait]
impl PasswordHasher for Plain {
    async fn hash(&self, p: &Password) -> Result<String, DomainError> {
        Ok(format!("h:{}", p.as_str()))
    }
    async fn verify(&self, p: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        Ok(hash == Some(format!("h:{p}").as_str()))
    }
}

#[derive(Default)]
struct Links {
    links: Mutex<Vec<(ShareToken, ShareLink)>>,
    grants: Mutex<Vec<(ShareLinkId, ShareToken)>>,
}

#[async_trait]
impl ShareLinkRepository for Links {
    async fn create(&self, token: &ShareToken, d: &ShareLinkDraft) -> Result<ShareLink, DomainError> {
        let mut links = self.links.lock().unwrap();
        let link = ShareLink {
            id: links.len() as i64 + 1,
            path: d.path.clone(),
            is_folder: d.is_folder,
            created_at: d.created_at,
            expires_at: d.expires_at,
            password: d.password.clone(),
            max_downloads: d.max_downloads,
            downloads: 0,
        };
        links.push((token.clone(), link.clone()));
        Ok(link)
    }
    async fn list(&self) -> Result<Vec<ShareLink>, DomainError> {
        Ok(self
            .links
            .lock()
            .unwrap()
            .iter()
            .rev()
            .map(|(_, l)| l.clone())
            .collect())
    }
    async fn delete(&self, id: ShareLinkId) -> Result<(), DomainError> {
        let mut links = self.links.lock().unwrap();
        let n = links.len();
        links.retain(|(_, l)| l.id != id);
        if links.len() == n {
            return Err(DomainError::NotFound("share link".into()));
        }
        Ok(())
    }
    async fn find_by_token(&self, token: &ShareToken) -> Result<Option<ShareLink>, DomainError> {
        let links = self.links.lock().unwrap();
        Ok(links.iter().find(|(t, _)| t == token).map(|(_, l)| l.clone()))
    }
    async fn count_download(&self, id: ShareLinkId, now: SystemTime) -> Result<bool, DomainError> {
        let mut links = self.links.lock().unwrap();
        let (_, link) = links.iter_mut().find(|(_, l)| l.id == id).unwrap();
        if !link.is_active(now) {
            return Ok(false);
        }
        link.downloads += 1;
        Ok(true)
    }
    async fn add_grant(
        &self,
        id: ShareLinkId,
        g: &ShareToken,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        self.grants.lock().unwrap().push((id, g.clone()));
        Ok(())
    }
    async fn has_grant(&self, id: ShareLinkId, g: &ShareToken, _: SystemTime) -> Result<bool, DomainError> {
        Ok(self
            .grants
            .lock()
            .unwrap()
            .iter()
            .any(|(l, t)| *l == id && t == g))
    }
}

/// `doc.txt` is a file, `Photos` a folder; anything else does not exist.
struct Content;

fn entry(path: &str, kind: EntryKind, size: u64) -> Entry {
    let path = RelativePath::parse(path).unwrap();
    Entry {
        name: path.name().unwrap_or_default().to_owned(),
        path,
        kind,
        size_bytes: size,
        modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
    }
}

#[async_trait]
impl ShareContent for Content {
    async fn stat(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        match path.as_str() {
            "doc.txt" => Ok(entry("doc.txt", EntryKind::File, CONTENT.len() as u64)),
            "Photos" => Ok(entry("Photos", EntryKind::Dir, 4096)),
            other => Err(DomainError::NotFound(other.into())),
        }
    }
    async fn list(&self, _: &RelativePath, inner: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        let child = |n: &str| {
            if inner.is_root() {
                n.to_owned()
            } else {
                format!("{inner}/{n}")
            }
        };
        Ok(vec![
            entry(&child("b.jpg"), EntryKind::File, 3),
            entry(&child("Trip"), EntryKind::Dir, 4096),
        ])
    }
    async fn download(
        &self,
        shared: &RelativePath,
        inner: &RelativePath,
        range: Option<ByteRange>,
    ) -> Result<Download, DomainError> {
        let name = if inner.is_root() { shared } else { inner };
        let entry = entry(name.as_str(), EntryKind::File, CONTENT.len() as u64);
        let body = |s: &'static str| ByteStream::new(stream::iter([Ok(Bytes::from_static(s.as_bytes()))]));
        Ok(match range.and_then(|r| r.resolve(entry.size_bytes)) {
            None => Download::Full {
                entry,
                body: body(CONTENT),
            },
            Some((first, last)) => Download::Partial {
                entry,
                first,
                last,
                body: body(&CONTENT[first as usize..=last as usize]),
            },
        })
    }
}

fn state() -> ShareLinksState {
    let repo = Arc::new(Links::default());
    let content = Arc::new(Content);
    let tokens = Arc::new(Tokens::default());
    let access = ShareAccess::new(repo.clone(), Arc::new(Fixed));
    ShareLinksState {
        create: CreateShareLink::new(
            repo.clone(),
            content.clone(),
            Arc::new(Plain),
            tokens.clone(),
            Arc::new(Fixed),
        ),
        list: ListShareLinks::new(repo.clone(), Arc::new(Fixed)),
        delete: DeleteShareLink::new(repo),
        open: OpenShare::new(access.clone(), content.clone()),
        unlock: UnlockShare::new(access.clone(), Arc::new(Plain), tokens),
        list_folder: ListSharedFolder::new(access.clone(), content.clone()),
        download: DownloadShared::new(access, content),
    }
}

fn app(state: ShareLinksState) -> axum::Router {
    axum::Router::new()
        .nest("/api/v1/share-links", share_links::routes(state.clone()))
        .nest(share_links::PUBLIC_PREFIX, share_links::public_routes(state))
        .layer(MockConnectInfo(SocketAddr::from(([192, 168, 0, 10], 50000))))
}

// ---- request helpers --------------------------------------------------------

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: Bytes,
}

impl Reply {
    fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or(serde_json::Value::Null)
    }
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |v| v.to_str().unwrap())
    }
}

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    extra: &[(&str, &str)],
    body: Option<serde_json::Value>,
) -> Reply {
    let mut req = Request::builder().method(method).uri(uri);
    for (k, v) in extra {
        req = req.header(*k, *v);
    }
    let body = match body {
        Some(json) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        headers,
        body,
    }
}

async fn create(app: &axum::Router, body: serde_json::Value) -> String {
    let reply = send(app, "POST", "/api/v1/share-links", &[], Some(body)).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.json());
    reply.json()["token"].as_str().unwrap().to_owned()
}

fn public(token: &str, rest: &str) -> String {
    format!("/api/public/share/{token}{rest}")
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn owner_creates_lists_and_revokes() {
    let app = app(state());
    let reply = send(
        &app,
        "POST",
        "/api/v1/share-links",
        &[],
        Some(serde_json::json!({ "path": "doc.txt", "expiresInSeconds": 3600, "password": "long enough", "maxDownloads": 2 })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    let created = reply.json();
    let token = created["token"].as_str().unwrap();
    assert_eq!(token.len(), 43);
    assert_eq!(created["urlPath"], format!("/s/{token}"));
    assert_eq!(created["link"]["expiresAt"], "2023-11-14T23:13:20Z");

    let list = send(&app, "GET", "/api/v1/share-links", &[], None).await;
    let json = list.json();
    assert_eq!(json[0]["path"], "doc.txt");
    assert_eq!(json[0]["hasPassword"], true);
    assert_eq!(json[0]["maxDownloads"], 2);
    assert_eq!(json[0]["active"], true);
    let text = String::from_utf8(list.body.to_vec()).unwrap();
    assert!(!text.contains(token) && !text.contains("long enough") && !text.contains("h:"));

    let id = json[0]["id"].as_i64().unwrap();
    let gone = send(&app, "DELETE", &format!("/api/v1/share-links/{id}"), &[], None).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    assert_eq!(
        send(&app, "GET", &public(token, ""), &[], None).await.status,
        StatusCode::NOT_FOUND
    );
    let again = send(&app, "DELETE", &format!("/api/v1/share-links/{id}"), &[], None).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn invalid_requests_are_refused() {
    let app = app(state());
    for body in [
        serde_json::json!({ "path": "" }),
        serde_json::json!({ "path": "../etc/passwd" }),
        serde_json::json!({ "path": "doc.txt", "expiresInSeconds": 0 }),
        serde_json::json!({ "path": "doc.txt", "maxDownloads": 0 }),
        serde_json::json!({ "path": "doc.txt", "password": "short" }),
    ] {
        let reply = send(&app, "POST", "/api/v1/share-links", &[], Some(body.clone())).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(reply.json()["code"], "invalid");
    }
    let missing = send(
        &app,
        "POST",
        "/api/v1/share-links",
        &[],
        Some(serde_json::json!({ "path": "nope" })),
    )
    .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn visitors_open_and_download_a_file() {
    let app = app(state());
    let token = create(&app, serde_json::json!({ "path": "doc.txt" })).await;
    let open = send(&app, "GET", &public(&token, ""), &[], None).await;
    assert_eq!(open.status, StatusCode::OK);
    assert_eq!(open.json()["locked"], false);
    assert_eq!(open.json()["item"]["name"], "doc.txt");
    assert_eq!(open.json()["item"]["isFolder"], false);
    assert_eq!(open.header("referrer-policy"), "no-referrer");
    assert_eq!(open.header("cache-control"), "no-store");

    let dl = send(&app, "GET", &public(&token, "/download"), &[], None).await;
    assert_eq!(dl.status, StatusCode::OK);
    assert_eq!(dl.body, CONTENT);
    assert!(dl.header("content-disposition").starts_with("attachment;"));
    assert_eq!(dl.header("x-content-type-options"), "nosniff");
    assert_eq!(dl.header("referrer-policy"), "no-referrer");

    let part = send(
        &app,
        "GET",
        &public(&token, "/download"),
        &[("range", "bytes=6-")],
        None,
    )
    .await;
    assert_eq!(part.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.body, "world");
    // A HEAD probe is refused, so it never uses up a download.
    let head = send(&app, "HEAD", &public(&token, "/download"), &[], None).await;
    assert_eq!(head.status, StatusCode::METHOD_NOT_ALLOWED);
    // A file link has no inner paths and no listing.
    let inner = send(&app, "GET", &public(&token, "/download?path=x"), &[], None).await;
    assert_eq!(inner.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        send(&app, "GET", &public(&token, "/list"), &[], None)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn folders_list_and_download_inside_only() {
    let app = app(state());
    let token = create(&app, serde_json::json!({ "path": "Photos" })).await;
    let list = send(&app, "GET", &public(&token, "/list?path=Trip"), &[], None).await;
    assert_eq!(list.status, StatusCode::OK);
    let json = list.json();
    assert_eq!(json["path"], "Trip");
    assert_eq!(json["entries"][0]["name"], "Trip");
    assert_eq!(json["entries"][1]["path"], "Trip/b.jpg");
    let dl = send(
        &app,
        "GET",
        &public(&token, "/download?path=Trip/b.jpg"),
        &[],
        None,
    )
    .await;
    assert_eq!(dl.status, StatusCode::OK);
    for bad in [
        "/list?path=../x",
        "/download?path=/etc/passwd",
        "/download?path=a/../../b",
        "/download",
    ] {
        let reply = send(&app, "GET", &public(&token, bad), &[], None).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[tokio::test]
async fn password_links_need_the_unlock_cookie() {
    let app = app(state());
    let token = create(
        &app,
        serde_json::json!({ "path": "doc.txt", "password": "long enough" }),
    )
    .await;
    let open = send(&app, "GET", &public(&token, ""), &[], None).await;
    assert_eq!(open.json()["locked"], true);
    assert!(open.json()["item"].is_null());
    let dl = send(&app, "GET", &public(&token, "/download"), &[], None).await;
    assert_eq!(dl.status, StatusCode::UNAUTHORIZED);

    let wrong = send(
        &app,
        "POST",
        &public(&token, "/unlock"),
        &[],
        Some(serde_json::json!({ "password": "nope nope" })),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    let right = send(
        &app,
        "POST",
        &public(&token, "/unlock"),
        &[],
        Some(serde_json::json!({ "password": "long enough" })),
    )
    .await;
    assert_eq!(right.status, StatusCode::NO_CONTENT);
    let set = right.header("set-cookie").to_owned();
    assert!(set.contains(&format!("Path=/api/public/share/{token};")), "{set}");
    assert!(set.contains("HttpOnly") && set.contains("SameSite=Strict"));
    let cookie = set.split(';').next().unwrap().to_owned();

    let open = send(&app, "GET", &public(&token, ""), &[("cookie", &cookie)], None).await;
    assert_eq!(open.json()["item"]["name"], "doc.txt");
    let dl = send(
        &app,
        "GET",
        &public(&token, "/download"),
        &[("cookie", &cookie)],
        None,
    )
    .await;
    assert_eq!(dl.status, StatusCode::OK);
}

#[tokio::test]
async fn repeated_wrong_passwords_are_rate_limited() {
    let app = app(state());
    let token = create(
        &app,
        serde_json::json!({ "path": "doc.txt", "password": "long enough" }),
    )
    .await;
    for _ in 0..5 {
        let r = send(
            &app,
            "POST",
            &public(&token, "/unlock"),
            &[],
            Some(serde_json::json!({ "password": "wrong one" })),
        )
        .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let r = send(
        &app,
        "POST",
        &public(&token, "/unlock"),
        &[],
        Some(serde_json::json!({ "password": "long enough" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn bad_tokens_all_look_the_same() {
    let app = app(state());
    let used = create(&app, serde_json::json!({ "path": "doc.txt", "maxDownloads": 1 })).await;
    assert_eq!(
        send(&app, "GET", &public(&used, "/download"), &[], None)
            .await
            .status,
        StatusCode::OK
    );
    let unknown = ShareToken::from_bytes([250; 32]).to_text();
    let mut bodies = Vec::new();
    for token in [unknown.as_str(), "short", "%2e%2e", used.as_str()] {
        for rest in ["", "/download", "/list"] {
            let reply = send(&app, "GET", &public(token, rest), &[], None).await;
            assert_eq!(reply.status, StatusCode::NOT_FOUND, "{token}{rest}");
            bodies.push(reply.body);
        }
    }
    assert!(bodies.windows(2).all(|w| w[0] == w[1]));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&bodies[0]).unwrap()["code"],
        "not_found"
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

#[tokio::test]
async fn owner_routes_need_a_session_but_public_ones_do_not() {
    let no = Arc::new(NoOne);
    let authenticate = Authenticate::new(no.clone(), Arc::new(Fixed));
    let auth = AuthState {
        status: GetAuthStatus::new(no.clone(), authenticate.clone()),
        setup: SetupAdmin::new(
            no.clone(),
            Arc::new(Plain),
            no.clone(),
            Arc::new(Fixed),
            Arc::new(Tokens::default()),
        ),
        login: Login::new(
            no.clone(),
            Arc::new(Plain),
            no.clone(),
            Arc::new(Fixed),
            Arc::new(Tokens::default()),
        ),
        logout: Logout::new(no),
        authenticate,
    };
    let s = state();
    let token = create(&app(s.clone()), serde_json::json!({ "path": "doc.txt" })).await;
    let guarded = axum::Router::new()
        .merge(protect(
            axum::Router::new().nest("/api/v1/share-links", share_links::routes(s.clone())),
            auth,
        ))
        .nest(share_links::PUBLIC_PREFIX, share_links::public_routes(s));
    for (method, uri) in [
        ("GET", "/api/v1/share-links"),
        ("POST", "/api/v1/share-links"),
        ("DELETE", "/api/v1/share-links/1"),
    ] {
        let reply = send(&guarded, method, uri, &[], None).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    assert_eq!(
        send(&guarded, "GET", &public(&token, ""), &[], None).await.status,
        StatusCode::OK
    );
}
