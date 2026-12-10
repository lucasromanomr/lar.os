use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::links::{Link, LinkStore, NewLink};

/// Most links one server keeps; past that the desktop stops being readable.
pub const MAX_LINKS: usize = 60;

/// Use case: pin a new link shortcut at the end of the list.
#[derive(Clone)]
pub struct AddLink {
    store: Arc<dyn LinkStore>,
}

impl std::fmt::Debug for AddLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddLink").finish_non_exhaustive()
    }
}

impl AddLink {
    pub fn new(store: Arc<dyn LinkStore>) -> Self {
        Self { store }
    }

    /// `Conflict` once [`MAX_LINKS`] are saved.
    // shortcut: two adds racing at 59 links can end at 61; harmless for a cap meant for tidiness.
    pub async fn execute(&self, link: NewLink) -> Result<Link, DomainError> {
        if self.store.list().await?.len() >= MAX_LINKS {
            return Err(DomainError::Conflict(format!("at most {MAX_LINKS} links")));
        }
        self.store.add(&link).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{MemoryLinks, new_link};
    use super::*;

    #[tokio::test]
    async fn adds_until_the_cap() {
        let store = Arc::new(MemoryLinks::default());
        let add = AddLink::new(store.clone());
        for i in 0..MAX_LINKS {
            add.execute(new_link(&format!("L{i}"), "https://example.com"))
                .await
                .unwrap();
        }
        let err = add
            .execute(new_link("One more", "https://example.com"))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        assert_eq!(store.list().await.unwrap().len(), MAX_LINKS);
    }
}
