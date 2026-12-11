//! Fakes of the source ports, for the store's use case tests.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::store::{
    Catalog, CatalogSource, FetchedCatalog, SourceCatalogs, SourceId, SourceKind, SourceUrl, StoreSource,
    StoreSources,
};

use super::fakes::catalog;

/// A source; `builtin` marks the shipped one.
pub fn source(id: &str, builtin: bool) -> StoreSource {
    StoreSource {
        id: SourceId::parse(id).unwrap(),
        name: format!("{id} store"),
        url: SourceUrl::parse(&format!("https://{id}.example/store.zip")).unwrap(),
        kind: SourceKind::Casaos,
        enabled: true,
        builtin,
    }
}

/// The source list, in memory.
#[derive(Default)]
pub struct FakeSources(pub Mutex<Vec<StoreSource>>);

impl FakeSources {
    pub fn with(sources: Vec<StoreSource>) -> Self {
        Self(Mutex::new(sources))
    }
}

#[async_trait]
impl StoreSources for FakeSources {
    async fn list(&self) -> Result<Vec<StoreSource>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn add(&self, source: &StoreSource) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(source.clone());
        Ok(())
    }

    async fn set_enabled(&self, id: &SourceId, enabled: bool) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let s = all
            .iter_mut()
            .find(|s| &s.id == id)
            .ok_or_else(|| DomainError::NotFound(id.to_string()))?;
        s.enabled = enabled;
        Ok(())
    }

    async fn remove(&self, id: &SourceId) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|s| &s.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound(id.to_string()));
        }
        Ok(())
    }
}

/// Each source's saved catalog, in memory.
#[derive(Default)]
pub struct FakeSaved(pub Mutex<HashMap<String, Arc<Catalog>>>);

impl FakeSaved {
    pub fn get(&self, id: &str) -> Option<Arc<Catalog>> {
        self.0.lock().unwrap().get(id).cloned()
    }
}

#[async_trait]
impl SourceCatalogs for FakeSaved {
    async fn load(&self, source: &SourceId) -> Result<Option<Arc<Catalog>>, DomainError> {
        Ok(self.get(source.as_str()))
    }

    async fn save(&self, source: &SourceId, catalog: Catalog) -> Result<Arc<Catalog>, DomainError> {
        let c = Arc::new(catalog);
        self.0.lock().unwrap().insert(source.to_string(), c.clone());
        Ok(c)
    }

    async fn remove(&self, source: &SourceId) -> Result<(), DomainError> {
        self.0.lock().unwrap().remove(source.as_str());
        Ok(())
    }
}

/// `Ok(Some(etag))`: a new catalog with that etag; `Ok(None)`: unchanged; `Err`: failure.
pub type Reply = Result<Option<String>, &'static str>;

/// Answers each source with its own reply (or `default`), remembering what it was asked.
pub struct FakeSource {
    pub default: Reply,
    pub per_source: Mutex<HashMap<String, Reply>>,
    /// `(source, etag)` of every fetch, in order.
    pub asked_with: Mutex<Vec<(String, Option<String>)>>,
    /// Fetches running right now, and the most ever at once.
    pub in_flight: AtomicUsize,
    pub max_parallel: AtomicUsize,
    /// Layout every fetched catalog reports.
    pub kind: SourceKind,
}

impl FakeSource {
    pub fn new(reply: Result<Option<&str>, &'static str>) -> Self {
        Self {
            default: reply.map(|e| e.map(str::to_owned)),
            per_source: Mutex::default(),
            asked_with: Mutex::default(),
            in_flight: AtomicUsize::default(),
            max_parallel: AtomicUsize::default(),
            kind: SourceKind::Casaos,
        }
    }

    /// Fetched catalogs report `kind` as their layout.
    pub fn of_kind(self, kind: SourceKind) -> Self {
        Self { kind, ..self }
    }

    /// `source` answers `reply` instead of the default.
    pub fn answering(self, source: &str, reply: Result<Option<&str>, &'static str>) -> Self {
        self.per_source
            .lock()
            .unwrap()
            .insert(source.into(), reply.map(|e| e.map(str::to_owned)));
        self
    }

    /// Etags asked with, for the sources in order.
    pub fn etags(&self) -> Vec<Option<String>> {
        self.asked_with
            .lock()
            .unwrap()
            .iter()
            .map(|(_, e)| e.clone())
            .collect()
    }
}

#[async_trait]
impl CatalogSource for FakeSource {
    async fn fetch(
        &self,
        source: &StoreSource,
        etag: Option<&str>,
    ) -> Result<Option<FetchedCatalog>, DomainError> {
        self.asked_with
            .lock()
            .unwrap()
            .push((source.id.to_string(), etag.map(str::to_owned)));
        let now = self.in_flight.fetch_add(1, SeqCst) + 1;
        self.max_parallel.fetch_max(now, SeqCst);
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        self.in_flight.fetch_sub(1, SeqCst);
        let reply = self
            .per_source
            .lock()
            .unwrap()
            .get(source.id.as_str())
            .cloned()
            .unwrap_or_else(|| self.default.clone());
        match reply {
            Ok(Some(new_etag)) => Ok(Some(FetchedCatalog {
                catalog: catalog_of(source, &new_etag),
                kind: self.kind,
            })),
            Ok(None) => Ok(None),
            Err(e) => Err(DomainError::external("catalog download", e)),
        }
    }
}

/// The test catalog as `source` would send it: every app marked with its id.
pub fn catalog_of(source: &StoreSource, etag: &str) -> Catalog {
    let c = catalog(etag);
    let apps = c
        .apps()
        .iter()
        .map(|a| lar_domain::store::StoreApp {
            store_id: source.id.to_string(),
            ..(**a).clone()
        })
        .collect();
    Catalog::new(
        apps,
        c.categories().to_vec(),
        c.featured().to_vec(),
        c.recommended().to_vec(),
        c.fetched_at(),
        c.source_etag().map(str::to_owned),
    )
}
