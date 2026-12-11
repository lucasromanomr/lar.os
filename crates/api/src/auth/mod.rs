mod cookie;
mod login;
mod logout;
mod require_session;
mod setup;
mod status;

use axum::Router;
use axum::routing::{get, post};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_domain::auth::User;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use cookie::read_token;
pub use require_session::require_session;
pub use status::AuthStatusDto;

/// Use cases of the auth feature.
#[derive(Debug, Clone)]
pub struct AuthState {
    pub status: GetAuthStatus,
    pub setup: SetupAdmin,
    pub login: Login,
    pub logout: Logout,
    pub authenticate: Authenticate,
}

/// Routes under `/api/v1/auth`, all reachable without a session.
pub fn routes(state: AuthState) -> Router {
    Router::new()
        .route("/status", get(status::handle))
        .route("/setup", post(setup::handle))
        .route("/login", post(login::handle))
        .route("/logout", post(logout::handle))
        .with_state(state)
}

/// Body of `POST /api/v1/auth/setup` and `POST /api/v1/auth/login`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CredentialsDto {
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for CredentialsDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialsDto")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

/// The signed-in user as the web UI sees it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuthUserDto {
    pub username: String,
}

impl From<User> for AuthUserDto {
    fn from(user: User) -> Self {
        Self {
            username: user.username.to_string(),
        }
    }
}
