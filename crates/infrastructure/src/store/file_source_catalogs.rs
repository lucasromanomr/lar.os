use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::store::{Catalog, CatalogCache, SourceCatalogs, SourceId};

use super::FileCatalogCache;

/// Adapter: each source's last catalog in `<root>/<source>/catalog.json`, in
/// the same format as the store's own cache. Nothing is kept in memory: the
/// joined catalog is the one the store reads, these are only read to rebuild it.
#[derive(Debug, Clone)]
pub struct FileSourceCatalogs {
    root: PathBuf,
}

impl FileSourceCatalogs {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn cache(&self, source: &SourceId) -> FileCatalogCache {
        // A SourceId is `[a-z0-9]{1,16}`, so it is always a plain folder name.
        FileCatalogCache::new(self.root.join(source.as_str()))
    }
}

#[async_trait]
impl SourceCatalogs for FileSourceCatalogs {
    async fn load(&self, source: &SourceId) -> Result<Option<Arc<Catalog>>, DomainError> {
        self.cache(source).load().await
    }

    async fn save(&self, source: &SourceId, catalog: Catalog) -> Result<Arc<Catalog>, DomainError> {
        self.cache(source).save(catalog).await
    }

    async fn remove(&self, source: &SourceId) -> Result<(), DomainError> {
        match tokio::fs::remove_dir_all(self.root.join(source.as_str())).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(DomainError::external("store source catalog", e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use lar_domain::store::{AppId, LocalizedText, StoreApp};

    use super::*;

    fn catalog() -> Catalog {
        let app = StoreApp {
            id: AppId::parse("web").unwrap(),
            store_id: "bear".into(),
            source_app_id: None,
            name: "Web".into(),
            tagline: LocalizedText::default(),
            description: LocalizedText::default(),
            release_notes: LocalizedText::default(),
            notes: LocalizedText::default(),
            category: "Tools".into(),
            developer: String::new(),
            author: String::new(),
            icon: String::new(),
            thumbnail: None,
            screenshots: vec![],
            architectures: vec![],
            main_service: "web".into(),
            web_port: Some(80),
            web_path: "/".into(),
            web_scheme: Default::default(),
            version: "1".into(),
            updated_at: None,
            compose: "services: {}".into(),
        };
        Catalog::new(
            vec![app],
            vec![],
            vec![],
            vec![],
            SystemTime::UNIX_EPOCH,
            Some("e1".into()),
        )
    }

    #[tokio::test]
    async fn saves_loads_and_removes_per_source() {
        let dir = tempfile::tempdir().unwrap();
        let saved = FileSourceCatalogs::new(dir.path());
        let bear = SourceId::parse("bear").unwrap();
        assert!(saved.load(&bear).await.unwrap().is_none());
        saved.save(&bear, catalog()).await.unwrap();
        let back = saved.load(&bear).await.unwrap().unwrap();
        assert_eq!(back.source_etag(), Some("e1"));
        assert_eq!(back.apps()[0].store_id, "bear");
        assert!(dir.path().join("bear/catalog.json").is_file());
        saved.remove(&bear).await.unwrap();
        saved.remove(&bear).await.unwrap();
        assert!(saved.load(&bear).await.unwrap().is_none());
    }
}
