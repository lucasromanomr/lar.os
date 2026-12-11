use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::{AccountStore, Avatar, Profile};

/// Use case: replace the avatar with an uploaded image, or remove it with `None`.
#[derive(Clone)]
pub struct SetAvatar {
    store: Arc<dyn AccountStore>,
}

impl std::fmt::Debug for SetAvatar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetAvatar").finish_non_exhaustive()
    }
}

impl SetAvatar {
    pub fn new(store: Arc<dyn AccountStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64, image: Option<Vec<u8>>) -> Result<Profile, DomainError> {
        let avatar = image.map(Avatar::parse).transpose()?;
        self.store.set_avatar(user_id, avatar.as_ref()).await?;
        self.store.profile(user_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fakes::AccountFakes;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage";

    #[tokio::test]
    async fn stores_then_removes() {
        let f = AccountFakes::default();
        let set = SetAvatar::new(f.store.clone());
        let profile = set.execute(1, Some(PNG.to_vec())).await.unwrap();
        assert!(profile.avatar_updated_at.is_some());
        assert!(f.store.avatar(1).await.unwrap().is_some());
        let profile = set.execute(1, None).await.unwrap();
        assert!(profile.avatar_updated_at.is_none());
        assert!(f.store.avatar(1).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn refuses_other_files() {
        let f = AccountFakes::default();
        let err = SetAvatar::new(f.store.clone())
            .execute(1, Some(b"<svg/>".to_vec()))
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("account_avatar_format"));
        assert!(f.store.avatar(1).await.unwrap().is_none());
    }
}
