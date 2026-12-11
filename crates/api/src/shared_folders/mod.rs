//! Folders shared with members: administrators choose them under
//! `/api/v1/shared-folders/users/{id}`; a member lists their own under
//! `/api/v1/account/shared-folders` and opens one in Files with `?space=<id>`.

mod list_mine;
mod list_user;
mod set_user;

use axum::Router;
use axum::routing::get;
use lar_application::shared_folders::{ListFolderGrants, SetFolderGrants};
use lar_domain::shared_folders::FolderGrant;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a member lists their shared folders (inside their account, which members reach).
pub const ACCOUNT_PREFIX: &str = "/api/v1/account/shared-folders";
/// Where administrators manage them (members never reach it).
pub const ADMIN_PREFIX: &str = "/api/v1/shared-folders";

/// Use cases of the shared folders feature.
#[derive(Debug, Clone)]
pub struct SharedFoldersState {
    pub list: ListFolderGrants,
    pub set: SetFolderGrants,
}

/// The member's own list.
pub fn routes(state: SharedFoldersState) -> Router {
    Router::new().route("/", get(list_mine::handle)).with_state(state)
}

/// The administrators' routes.
pub fn admin_routes(state: SharedFoldersState) -> Router {
    Router::new()
        .route("/users/{id}", get(list_user::handle).put(set_user::handle))
        .with_state(state)
}

/// One folder shared with a member.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedFolderDto {
    /// The `space` to pass to the files routes.
    #[ts(type = "number")]
    pub id: i64,
    /// Relative to the files root; for administrators only (members get an empty string).
    pub path: String,
    pub name: String,
    pub writable: bool,
}

impl SharedFolderDto {
    fn new(grant: FolderGrant, with_path: bool) -> Self {
        Self {
            id: grant.id,
            name: grant.name().to_owned(),
            path: if with_path {
                grant.path.to_string()
            } else {
                String::new()
            },
            writable: grant.writable,
        }
    }
}

/// One folder in `PUT /api/v1/shared-folders/users/{id}`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedFolderRequest {
    pub path: String,
    pub writable: bool,
}

/// Body of `PUT /api/v1/shared-folders/users/{id}`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetSharedFoldersRequest {
    pub folders: Vec<SharedFolderRequest>,
}
