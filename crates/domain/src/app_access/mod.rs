//! Which installed apps each member may use. Administrators use every app; a member uses
//! only the apps an administrator granted them (`docs/features/app-access.md`).

mod app_access_store;
mod granted_apps;

pub use app_access_store::AppAccessStore;
pub use granted_apps::{GrantedApps, MAX_GRANTS};
