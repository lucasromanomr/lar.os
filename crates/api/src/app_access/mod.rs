//! `/api/v1/app-access`: administrators choose which installed apps each member may use.
//! Members never get here (`auth::limit_members`); they only see the result in
//! `GET /api/v1/apps` and at the gateway.

mod get;
mod groups;
mod set;
mod usage;

use axum::Router;
use axum::routing::get;
use lar_application::app_access::{GetAppAccess, ManageGroups, SetAppAccess};
use lar_domain::app_access::GrantedApps;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Use cases of the app access feature.
#[derive(Debug, Clone)]
pub struct AppAccessState {
    pub usage: lar_application::app_access::HomeUsage,
    pub groups: ManageGroups,
    pub get: GetAppAccess,
    pub set: SetAppAccess,
}

/// Routes under `/api/v1/app-access`.
pub fn routes(state: AppAccessState) -> Router {
    Router::new()
        .route("/users/{id}", get(get::handle).put(set::handle))
        .route("/groups", get(groups::list).post(groups::save))
        .route("/groups/{id}/{revision}", axum::routing::delete(groups::remove))
        .route("/usage", get(usage::list))
        .route("/usage/mine", get(usage::mine))
        .route("/usage/{user}", axum::routing::put(usage::configure))
        .with_state(state)
}

/// The apps one member may use, in both directions of `/api/v1/app-access/users/{id}`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAccessDto {
    pub apps: Vec<String>,
}

impl From<GrantedApps> for AppAccessDto {
    fn from(granted: GrantedApps) -> Self {
        Self {
            apps: granted.iter().map(str::to_owned).collect(),
        }
    }
}
