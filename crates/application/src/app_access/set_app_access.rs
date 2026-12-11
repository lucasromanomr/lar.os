use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::app_access::{AppAccessStore, GrantedApps};

/// Use case: an administrator replaces the apps a member may use. Ids of apps that are not
/// installed are kept, so an app keeps its grants while it is reinstalled.
#[derive(Clone)]
pub struct SetAppAccess {
    store: Arc<dyn AppAccessStore>,
}

impl std::fmt::Debug for SetAppAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetAppAccess").finish_non_exhaustive()
    }
}

impl SetAppAccess {
    pub fn new(store: Arc<dyn AppAccessStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64, ids: &[String]) -> Result<GrantedApps, DomainError> {
        let apps = GrantedApps::parse(ids.iter().map(String::as_str))?;
        self.store.replace(user_id, &apps).await?;
        Ok(apps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_access::fakes::Grants;

    #[tokio::test]
    async fn replaces_the_grants_after_checking_the_ids() {
        let grants = Arc::new(Grants::default());
        let set = SetAppAccess::new(grants.clone());
        set.execute(2, &["immich".into(), "jellyfin".into()])
            .await
            .unwrap();
        set.execute(2, &["jellyfin".into()]).await.unwrap();
        assert_eq!(
            grants.granted(2).await.unwrap(),
            GrantedApps::parse(["jellyfin"]).unwrap()
        );
        assert!(set.execute(2, &["Bad Id".into()]).await.is_err());
        assert!(set.execute(404, &[]).await.is_err());
    }
}
