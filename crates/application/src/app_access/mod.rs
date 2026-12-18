//! Use cases of the app access feature: which installed apps each member may use.

mod get_app_access;
mod groups;
mod set_app_access;
mod usage;

pub use get_app_access::GetAppAccess;
pub use groups::ManageGroups;
pub use set_app_access::SetAppAccess;
pub use usage::HomeUsage;

#[cfg(test)]
pub(crate) mod fakes {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use lar_domain::DomainError;
    use lar_domain::app_access::{AppAccessStore, GrantedApps};

    /// Grants in memory; user 404 does not exist.
    #[derive(Default)]
    pub struct Grants(pub Mutex<HashMap<i64, GrantedApps>>);

    #[async_trait]
    impl AppAccessStore for Grants {
        async fn granted(&self, user_id: i64) -> Result<GrantedApps, DomainError> {
            Ok(self.0.lock().unwrap().get(&user_id).cloned().unwrap_or_default())
        }

        async fn replace(&self, user_id: i64, apps: &GrantedApps) -> Result<(), DomainError> {
            if user_id == 404 {
                return Err(DomainError::NotFound(format!("user {user_id}")));
            }
            self.0.lock().unwrap().insert(user_id, apps.clone());
            Ok(())
        }
    }
}
