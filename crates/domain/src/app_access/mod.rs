//! Which installed apps each member may use. Administrators use every app; a member uses
//! only the apps an administrator granted them (`docs/features/app-access.md`).

mod app_access_store;
mod granted_apps;
mod groups;
mod usage;

pub use app_access_store::AppAccessStore;
pub use granted_apps::{GrantedApps, MAX_GRANTS};
pub use groups::{AccessGroup, GroupStore};
pub use usage::{HomeSize, HomeSizes, warning_due};
