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
use axum::{Extension, Router, middleware};
use http_body_util::BodyExt;
use lar_api::auth::limit_members;
use lar_api::users::{self, UsersState};
use lar_application::account::GetAvatar;
use lar_application::users::{CreateUser, DeleteUser, ListUsers, ResetUserPassword, UpdateUserRole};
use lar_domain::DomainError;
use lar_domain::account::{AccountStore, Avatar, DisplayName, Profile};
use lar_domain::auth::{Password, PasswordHasher, Role, User, Username};
use lar_domain::users::{UserAdmin, UserEntry};
use serde_json::{Value, json};
use tower::ServiceExt;

fn user(id: i64, name: &str, role: Role) -> User {
    User {
        id,
        username: Username::parse(name).unwrap(),
        role,
    }
}

/// Accounts in memory; the store keeps one administrator, as the real one does.
struct Accounts(Mutex<Vec<User>>);

#[async_trait]
impl UserAdmin for Accounts {
    async fn list(&self) -> Result<Vec<UserEntry>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|u| UserEntry {
                profile: Profile {
                    user_id: u.id,
                    username: u.username.clone(),
                    display_name: None,
                    avatar_updated_at: None,
                    created_at: SystemTime::UNIX_EPOCH,
                },
                role: u.role,
            })
            .collect())
    }
    async fn find(&self, id: i64) -> Result<Option<User>, DomainError> {
        Ok(self.0.lock().unwrap().iter().find(|u| u.id == id).cloned())
    }
    async fn create(&self, username: &Username, _: &str, role: Role) -> Result<User, DomainError> {
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|u| &u.username == username) {
            return Err(DomainError::conflict("users_name_taken", "taken").with("name", username));
        }
        let created = user(all.len() as i64 + 1, username.as_str(), role);
        all.push(created.clone());
        Ok(created)
    }
    async fn set_role(&self, id: i64, role: Role) -> Result<bool, DomainError> {
        let mut all = self.0.lock().unwrap();
        let admins = all.iter().filter(|u| u.role.is_admin()).count();
        let u = all
            .iter_mut()
            .find(|u| u.id == id)
            .ok_or(DomainError::NotFound("user".into()))?;
        if u.role.is_admin() && !role.is_admin() && admins == 1 {
            return Ok(false);
        }
        u.role = role;
        Ok(true)
    }
    async fn reset_password(&self, id: i64, _: &str) -> Result<(), DomainError> {
        self.find(id)
            .await?
            .map(|_| ())
            .ok_or(DomainError::NotFound("user".into()))
    }
    async fn delete(&self, id: i64) -> Result<bool, DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|u| u.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound("user".into()));
        }
        Ok(true)
    }
}

/// No photos.
struct NoPhotos;

#[async_trait]
impl AccountStore for NoPhotos {
    async fn profile(&self, _: i64) -> Result<Profile, DomainError> {
        Err(DomainError::NotFound("account".into()))
    }
    async fn set_display_name(&self, _: i64, _: Option<&DisplayName>) -> Result<(), DomainError> {
        Ok(())
    }
    async fn set_avatar(&self, _: i64, _: Option<&Avatar>) -> Result<(), DomainError> {
        Ok(())
    }
    async fn avatar(&self, _: i64) -> Result<Option<Avatar>, DomainError> {
        Ok(None)
    }
    async fn password_hash(&self, _: i64) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn set_password_hash(&self, _: i64, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

struct Plain;

#[async_trait]
impl PasswordHasher for Plain {
    async fn hash(&self, password: &Password) -> Result<String, DomainError> {
        Ok(password.as_str().to_owned())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

/// The users routes as `actor` sees them, behind the member limit like in the real app.
fn app(actor: User) -> Router {
    let admin = Arc::new(Accounts(Mutex::new(vec![user(1, "lucas", Role::Admin)])));
    let state = UsersState {
        list: ListUsers::new(admin.clone()),
        create: CreateUser::new(admin.clone(), Arc::new(Plain)),
        update_role: UpdateUserRole::new(admin.clone()),
        reset_password: ResetUserPassword::new(admin.clone(), Arc::new(Plain)),
        delete: DeleteUser::new(admin),
        avatar: GetAvatar::new(Arc::new(NoPhotos)),
    };
    Router::new()
        .nest("/api/v1/users", users::routes(state))
        .route_layer(middleware::from_fn(limit_members))
        .layer(Extension(actor))
}

async fn call(app: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn an_admin_adds_promotes_resets_and_removes_a_user() {
    let app = app(user(1, "lucas", Role::Admin));
    let new = json!({ "username": "Ana", "password": "ana-password", "role": "member" });
    let (status, body) = call(&app, "POST", "/api/v1/users", new).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["username"], "ana");
    assert_eq!(body["role"], "member");
    let id = body["id"].as_i64().unwrap();

    let (status, list) = call(&app, "GET", "/api/v1/users", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 2);

    let (status, _) = call(
        &app,
        "PATCH",
        &format!("/api/v1/users/{id}"),
        json!({ "role": "admin" }),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(
        &app,
        "POST",
        &format!("/api/v1/users/{id}/password"),
        json!({ "password": "fresh-password" }),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&app, "DELETE", &format!("/api/v1/users/{id}"), Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&app, "GET", &format!("/api/v1/users/{id}/avatar"), Value::Null).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rules_come_back_with_their_codes() {
    let app = app(user(1, "lucas", Role::Admin));
    let taken = json!({ "username": "lucas", "password": "ana-password", "role": "member" });
    let (status, body) = call(&app, "POST", "/api/v1/users", taken).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "users_name_taken");
    assert_eq!(body["params"]["name"], "lucas");

    let short = json!({ "username": "ana", "password": "x", "role": "member" });
    let (status, body) = call(&app, "POST", "/api/v1/users", short).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "users_password_too_short");

    let (status, body) = call(&app, "PATCH", "/api/v1/users/1", json!({ "role": "member" })).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "users_change_own_role");
    let (_, body) = call(&app, "DELETE", "/api/v1/users/1", Value::Null).await;
    assert_eq!(body["code"], "users_delete_self");
}

#[tokio::test]
async fn members_cannot_manage_users() {
    let app = app(user(2, "ana", Role::Member));
    let (status, body) = call(&app, "GET", "/api/v1/users", Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "forbidden");
    let new = json!({ "username": "eve", "password": "eve-password", "role": "admin" });
    let (status, _) = call(&app, "POST", "/api/v1/users", new).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn needs_a_session() {
    let response = support::no_session::without_session(app(user(1, "lucas", Role::Admin)))
        .oneshot(Request::get("/api/v1/users").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
