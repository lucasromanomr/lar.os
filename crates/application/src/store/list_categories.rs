use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::store::{CatalogCache, StoreCategory};

/// Use case: the store's categories with how many apps each has for this server.
#[derive(Clone)]
pub struct ListCategories {
    cache: Arc<dyn CatalogCache>,
    arch: Option<String>,
}

impl std::fmt::Debug for ListCategories {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListCategories")
            .field("arch", &self.arch)
            .finish_non_exhaustive()
    }
}

impl ListCategories {
    pub fn new(cache: Arc<dyn CatalogCache>, arch: Option<String>) -> Self {
        Self { cache, arch }
    }

    pub async fn execute(&self) -> Result<Vec<StoreCategory>, DomainError> {
        Ok(self
            .cache
            .current()
            .map(|c| c.categories_for(self.arch.as_deref()))
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeCache, catalog};
    use super::*;

    #[tokio::test]
    async fn counts_only_apps_for_this_server() {
        let list = ListCategories::new(Arc::new(FakeCache::with(catalog("v1"))), Some("arm64".into()));
        let got: Vec<(String, u32)> = list
            .execute()
            .await
            .unwrap()
            .into_iter()
            .map(|c| (c.name, c.count))
            .collect();
        assert_eq!(got, [("Media".to_owned(), 2), ("Tools".to_owned(), 1)]);
    }

    #[tokio::test]
    async fn empty_without_catalog() {
        let list = ListCategories::new(Arc::new(FakeCache::default()), None);
        assert!(list.execute().await.unwrap().is_empty());
    }
}
