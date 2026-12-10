use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::links::{Link, LinkStore, NewLink};

/// Use case: rename a link or change where it goes.
#[derive(Clone)]
pub struct UpdateLink {
    store: Arc<dyn LinkStore>,
}

impl std::fmt::Debug for UpdateLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateLink").finish_non_exhaustive()
    }
}

impl UpdateLink {
    pub fn new(store: Arc<dyn LinkStore>) -> Self {
        Self { store }
    }

    /// `NotFound` when there is no such link.
    pub async fn execute(&self, id: i64, link: NewLink) -> Result<Link, DomainError> {
        self.store.update(id, &link).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{MemoryLinks, new_link};
    use super::*;

    #[tokio::test]
    async fn changes_title_and_address_or_reports_a_missing_link() {
        let store = Arc::new(MemoryLinks::default());
        let saved = store
            .add(&new_link("Router", "http://192.168.1.1"))
            .await
            .unwrap();
        let update = UpdateLink::new(store.clone());
        let changed = update
            .execute(saved.id, new_link("Modem", "http://192.168.0.1"))
            .await
            .unwrap();
        assert_eq!(
            (changed.title.as_str(), changed.url.as_str()),
            ("Modem", "http://192.168.0.1")
        );
        let err = update
            .execute(99, new_link("X", "https://x.y"))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
    }
}
