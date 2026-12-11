use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::{AccountStore, DisplayName, Profile};

/// Use case: change the display name; blank clears it.
#[derive(Clone)]
pub struct UpdateProfile {
    store: Arc<dyn AccountStore>,
}

impl std::fmt::Debug for UpdateProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateProfile").finish_non_exhaustive()
    }
}

impl UpdateProfile {
    pub fn new(store: Arc<dyn AccountStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64, display_name: &str) -> Result<Profile, DomainError> {
        let name = DisplayName::parse_optional(display_name)?;
        self.store.set_display_name(user_id, name.as_ref()).await?;
        self.store.profile(user_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fakes::AccountFakes;

    #[tokio::test]
    async fn sets_and_clears_the_name() {
        let f = AccountFakes::default();
        let update = UpdateProfile::new(f.store.clone());
        let profile = update.execute(1, " Lucas ").await.unwrap();
        assert_eq!(profile.display_name.unwrap().as_str(), "Lucas");
        assert!(update.execute(1, "").await.unwrap().display_name.is_none());
    }

    #[tokio::test]
    async fn refuses_a_bad_name() {
        let f = AccountFakes::default();
        let err = UpdateProfile::new(f.store.clone())
            .execute(1, "a\u{7}b")
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("account_display_name_invalid"));
    }
}
