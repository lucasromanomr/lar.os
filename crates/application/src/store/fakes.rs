//! In-memory catalog ports shared by the store use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::store::{Catalog, CatalogSource, CatalogStore, Category, StoreApp};

#[derive(Debug, Default)]
pub struct MemoryStore(pub Mutex<Arc<Catalog>>);

#[async_trait]
impl CatalogStore for MemoryStore {
    fn current(&self) -> Arc<Catalog> {
        self.0.lock().unwrap().clone()
    }

    async fn replace(&self, catalog: Catalog) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Arc::new(catalog);
        Ok(())
    }
}

/// A source that answers with `Ok(catalog)` or fails as if offline.
pub struct FixedSource(pub Option<Catalog>);

#[async_trait]
impl CatalogSource for FixedSource {
    async fn fetch(&self) -> Result<Catalog, DomainError> {
        self.0
            .clone()
            .ok_or_else(|| DomainError::external("store download", "offline"))
    }
}

pub fn app(id: &str, category: &str) -> StoreApp {
    StoreApp {
        id: AppId::parse(id).unwrap(),
        name: id.to_uppercase(),
        tagline: format!("{id} tagline"),
        description: String::new(),
        category: category.into(),
        developer: String::new(),
        icon: String::new(),
        screenshots: vec![],
        architectures: vec![],
        main_service: id.into(),
        web_port: None,
        web_path: "/".into(),
        version: "1".into(),
        ports: vec![],
        compose: Arc::from(""),
    }
}

pub fn catalog() -> Catalog {
    Catalog {
        apps: vec![app("jellyfin", "Media"), app("gitea", "Developer")],
        categories: vec![Category {
            name: "Media".into(),
            icon: "play".into(),
            description: "Media apps".into(),
        }],
        refreshed_at: Some(1_700_000_000),
    }
}

pub fn store_with(catalog: Catalog) -> Arc<MemoryStore> {
    Arc::new(MemoryStore(Mutex::new(Arc::new(catalog))))
}
