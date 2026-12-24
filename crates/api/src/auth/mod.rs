pub(crate) mod cookie;
mod login;
mod logout;
mod member_access;
mod require_session;
mod setup;
mod status;

use axum::Router;
use axum::routing::{get, post};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_domain::auth::{Role, User};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub(crate) use cookie::session as session_cookie;
pub use cookie::{Reach, read_token};
pub use member_access::{limit_members, member_may};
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
    pub role: RoleDto,
}

impl From<User> for AuthUserDto {
    fn from(user: User) -> Self {
        Self {
            username: user.username.to_string(),
            role: user.role.into(),
        }
    }
}

/// A user's role on the wire: `admin` runs the server, `member` uses what is shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RoleDto {
    Admin,
    Member,
}

impl From<Role> for RoleDto {
    fn from(role: Role) -> Self {
        match role {
            Role::Admin => Self::Admin,
            Role::Member => Self::Member,
        }
    }
}

impl From<RoleDto> for Role {
    fn from(role: RoleDto) -> Self {
        match role {
            RoleDto::Admin => Self::Admin,
            RoleDto::Member => Self::Member,
        }
    }
}
