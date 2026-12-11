#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod no_session;
}

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::{Extension, Router};
use http_body_util::BodyExt;
use lar_api::account::{self, AccountState};
use lar_application::account::{
    ChangePassword, GetAvatar, GetProfile, ListSessions, RevokeOtherSessions, RevokeSession, SetAvatar,
    TouchSession, UpdateProfile,
};
use lar_domain::DomainError;
use lar_domain::account::{
    AccountStore, Avatar, DisplayName, Profile, SessionClient, SessionDirectory, SessionInfo,
};
use lar_domain::auth::{Clock, Password, PasswordHasher, SessionToken, User, Username};
use serde_json::{Value, json};
use tower::ServiceExt;

/// The cookie of session 1 (token bytes all 1).
const COOKIE: &str = "lar_session=AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE";

#[derive(Default)]
struct Account {
    name: Mutex<Option<DisplayName>>,
    avatar: Mutex<Option<Avatar>>,
    hash: Mutex<String>,
}

#[async_trait]
impl AccountStore for Account {
    async fn profile(&self, user_id: i64) -> Result<Profile, DomainError> {
        Ok(Profile {
            user_id,
            username: Username::parse("lucas").unwrap(),
            display_name: self.name.lock().unwrap().clone(),
            avatar_updated_at: self
                .avatar
                .lock()
                .unwrap()
                .as_ref()
                .map(|_| SystemTime::UNIX_EPOCH),
            created_at: SystemTime::UNIX_EPOCH,
        })
    }
    async fn set_display_name(&self, _: i64, name: Option<&DisplayName>) -> Result<(), DomainError> {
        *self.name.lock().unwrap() = name.cloned();
        Ok(())
    }
    async fn set_avatar(&self, _: i64, avatar: Option<&Avatar>) -> Result<(), DomainError> {
        *self.avatar.lock().unwrap() = avatar.cloned();
        Ok(())
    }
    async fn avatar(&self, _: i64) -> Result<Option<Avatar>, DomainError> {
        Ok(self.avatar.lock().unwrap().clone())
    }
    async fn password_hash(&self, _: i64) -> Result<String, DomainError> {
        Ok(self.hash.lock().unwrap().clone())
    }
    async fn set_password_hash(&self, _: i64, hash: &str) -> Result<(), DomainError> {
        hash.clone_into(&mut self.hash.lock().unwrap());
        Ok(())
    }
}

/// Sessions 1 (this browser) and 2 (another one), both of user 1.
struct Sessions(Mutex<Vec<i64>>);

#[async_trait]
impl SessionDirectory for Sessions {
    async fn touch(&self, _: &SessionToken, _: &SessionClient, _: SystemTime) -> Result<(), DomainError> {
        Ok(())
    }
    async fn list(
        &self,
        _: i64,
        current: &SessionToken,
        now: SystemTime,
    ) -> Result<Vec<SessionInfo>, DomainError> {
        let ids = self.0.lock().unwrap();
        Ok(ids
            .iter()
            .map(|&id| SessionInfo {
                id,
                created_at: now,
                last_seen_at: now,
                expires_at: now,
                client: SessionClient::new(Some("Safari"), "10.0.0.2".parse().ok()),
                current: current.as_bytes()[0] as i64 == id,
            })
            .collect())
    }
    async fn revoke(&self, _: i64, id: i64) -> Result<(), DomainError> {
        let mut ids = self.0.lock().unwrap();
        let before = ids.len();
        ids.retain(|&i| i != id);
        if ids.len() == before {
            return Err(DomainError::NotFound("session".into()));
        }
        Ok(())
    }
    async fn revoke_others(&self, _: i64, keep: &SessionToken) -> Result<u64, DomainError> {
        let mut ids = self.0.lock().unwrap();
        let before = ids.len();
        ids.retain(|&i| i == keep.as_bytes()[0] as i64);
        Ok((before - ids.len()) as u64)
    }
}

struct Plain;

#[async_trait]
impl PasswordHasher for Plain {
    async fn hash(&self, password: &Password) -> Result<String, DomainError> {
        Ok(format!("h:{}", password.as_str()))
    }
    async fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        Ok(hash == Some(format!("h:{password}").as_str()))
    }
}

impl Clock for Plain {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

fn app() -> Router {
    let store = Arc::new(Account {
        hash: Mutex::new("h:old-password".into()),
        ..Account::default()
    });
    let sessions = Arc::new(Sessions(Mutex::new(vec![1, 2])));
    let state = AccountState {
        profile: GetProfile::new(store.clone()),
        update_profile: UpdateProfile::new(store.clone()),
        avatar: GetAvatar::new(store.clone()),
        set_avatar: SetAvatar::new(store.clone()),
        change_password: ChangePassword::new(store, Arc::new(Plain), sessions.clone()),
        sessions: ListSessions::new(sessions.clone(), Arc::new(Plain)),
        revoke: RevokeSession::new(sessions.clone()),
        revoke_others: RevokeOtherSessions::new(sessions.clone()),
        touch: TouchSession::new(sessions, Arc::new(Plain)),
    };
    let lucas = User {
        id: 1,
        username: Username::parse("lucas").unwrap(),
        role: lar_domain::auth::Role::Admin,
    };
    Router::new()
        .nest("/api/v1/account", account::routes(state))
        .layer(Extension(lucas))
}

async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Body,
    content_type: &str,
) -> (StatusCode, Vec<u8>, Option<String>) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, COOKIE)
        .header(header::CONTENT_TYPE, content_type)
        .body(body)
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let kind = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_owned());
    let bytes = response.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, bytes, kind)
}

async fn json_call(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let (status, bytes, _) = send(app, method, uri, Body::from(body.to_string()), "application/json").await;
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn profile_reads_and_updates_the_display_name() {
    let app = app();
    let (status, body) = json_call(&app, "GET", "/api/v1/account/profile", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["username"], "lucas");
    assert_eq!(body["displayName"], Value::Null);

    let (status, body) = json_call(
        &app,
        "PATCH",
        "/api/v1/account/profile",
        json!({ "displayName": " Lucas " }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["displayName"], "Lucas");

    let long = "x".repeat(65);
    let (status, body) = json_call(
        &app,
        "PATCH",
        "/api/v1/account/profile",
        json!({ "displayName": long }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "account_display_name_too_long");
    assert_eq!(body["params"]["max"], "64");
}

#[tokio::test]
async fn avatar_upload_serve_and_remove() {
    let app = app();
    let png = b"\x89PNG\r\n\x1a\npixels".to_vec();
    let (status, bytes, _) = send(
        &app,
        "PUT",
        "/api/v1/account/avatar",
        Body::from(png.clone()),
        "image/png",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(body["avatarUpdatedAt"].is_string());

    let (status, bytes, kind) = send(&app, "GET", "/api/v1/account/avatar", Body::empty(), "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bytes, png);
    assert_eq!(kind.as_deref(), Some("image/png"));

    // The client's claimed type does not matter: SVG is refused by its bytes.
    let svg = Body::from("<svg onload=alert(1)/>");
    let (status, bytes, _) = send(&app, "PUT", "/api/v1/account/avatar", svg, "image/png").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["code"], "account_avatar_format");

    let (status, _, _) = send(&app, "DELETE", "/api/v1/account/avatar", Body::empty(), "").await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = send(&app, "GET", "/api/v1/account/avatar", Body::empty(), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn too_big_avatar_is_refused() {
    let mut big = b"\x89PNG\r\n\x1a\n".to_vec();
    big.resize(Avatar::MAX_BYTES + 1, 0);
    let (status, bytes, _) = send(
        &app(),
        "PUT",
        "/api/v1/account/avatar",
        Body::from(big),
        "image/png",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["code"], "account_avatar_too_large");
}

#[tokio::test]
async fn password_change_checks_the_current_one_and_signs_out_others() {
    let app = app();
    let wrong = json!({ "currentPassword": "guess", "newPassword": "brand-new-pass" });
    let (status, body) = json_call(&app, "POST", "/api/v1/account/password", wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "account_wrong_password");

    let short = json!({ "currentPassword": "old-password", "newPassword": "short" });
    let (status, body) = json_call(&app, "POST", "/api/v1/account/password", short).await;
    assert_eq!(body["code"], "account_password_too_short");
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let right = json!({ "currentPassword": "old-password", "newPassword": "brand-new-pass" });
    let (status, _) = json_call(&app, "POST", "/api/v1/account/password", right).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, list) = json_call(&app, "GET", "/api/v1/account/sessions", Value::Null).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn sessions_list_revoke_and_revoke_others() {
    let app = app();
    let (status, list) = json_call(&app, "GET", "/api/v1/account/sessions", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list[0]["current"], true);
    assert_eq!(list[1]["current"], false);
    assert_eq!(list[1]["userAgent"], "Safari");
    assert_eq!(list[1]["ip"], "10.0.0.2");

    let (status, _) = json_call(&app, "DELETE", "/api/v1/account/sessions/9", Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = json_call(&app, "DELETE", "/api/v1/account/sessions/2", Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, body) = json_call(
        &app,
        "POST",
        "/api/v1/account/sessions/revoke-others",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["revoked"], 0);
}

#[tokio::test]
async fn needs_a_session() {
    let response = support::no_session::without_session(app())
        .oneshot(
            Request::get("/api/v1/account/profile")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
