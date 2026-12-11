//! `/api/v1/users`: administrators manage the accounts of the server. Members never get
//! here (`auth::limit_members`).

mod create;
mod delete;
mod list;
mod reset_password;
mod update;

use axum::Router;
use axum::routing::{get, post};
use lar_application::account::GetAvatar;
use lar_application::users::{CreateUser, DeleteUser, ListUsers, ResetUserPassword, UpdateUserRole};
use lar_domain::users::UserEntry;
use serde::Serialize;
use ts_rs::TS;

pub use create::NewUserDto;
pub use reset_password::ResetPasswordDto;
pub use update::UpdateUserDto;

use crate::account::rfc3339;
use crate::auth::RoleDto;

/// Use cases of the users feature.
#[derive(Debug, Clone)]
pub struct UsersState {
    pub list: ListUsers,
    pub create: CreateUser,
    pub update_role: UpdateUserRole,
    pub reset_password: ResetUserPassword,
    pub delete: DeleteUser,
    pub avatar: GetAvatar,
}

/// Routes under `/api/v1/users`.
pub fn routes(state: UsersState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route(
            "/{id}",
            axum::routing::patch(update::handle).delete(delete::handle),
        )
        .route("/{id}/password", post(reset_password::handle))
        .route("/{id}/avatar", get(list::avatar))
        .with_state(state)
}

/// One account in the administrators' list.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UserDto {
    #[ts(type = "number")]
    pub id: i64,
    pub username: String,
    pub display_name: Option<String>,
    pub role: RoleDto,
    /// When the photo last changed, `null` without one (`/api/v1/users/{id}/avatar?v=`).
    pub avatar_updated_at: Option<String>,
    pub created_at: String,
}

impl From<UserEntry> for UserDto {
    fn from(e: UserEntry) -> Self {
        Self {
            id: e.profile.user_id,
            username: e.profile.username.to_string(),
            display_name: e.profile.display_name.map(|n| n.to_string()),
            role: e.role.into(),
            avatar_updated_at: e.profile.avatar_updated_at.map(rfc3339),
            created_at: rfc3339(e.profile.created_at),
        }
    }
}
