//! Use case: the publications list.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{Publication, PublicationStore};

/// Use case: every host name published through the tunnel.
#[derive(Clone)]
pub struct ListPublications {
    publications: Arc<dyn PublicationStore>,
}

impl std::fmt::Debug for ListPublications {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListPublications").finish_non_exhaustive()
    }
}

impl ListPublications {
    pub fn new(publications: Arc<dyn PublicationStore>) -> Self {
        Self { publications }
    }

    pub async fn execute(&self) -> Result<Vec<Publication>, DomainError> {
        self.publications.list().await
    }
}
