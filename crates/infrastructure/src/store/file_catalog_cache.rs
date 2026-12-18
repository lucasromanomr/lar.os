//! Atomic archive cache with an optional in-memory LarOS selection.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::WebScheme;
use lar_domain::store::{AppId, Catalog, CatalogCache, LocalizedText, StoreApp, StoreCategory};
use serde::{Deserialize, Serialize};

const WHAT: &str = "app catalog cache";
/// Bump when the file layout changes; older files are then ignored and fetched again.
/// 2: apps carry their web scheme. 3: apps carry their install notes.
const FORMAT: u32 = 3;

/// Adapter: keeps the current catalog in memory and in `<dir>/catalog.json`,
/// written atomically (temporary file, then rename).
#[derive(Debug)]
pub struct FileCatalogCache {
    path: PathBuf,
    selection: Option<Arc<Catalog>>,
    current: RwLock<Option<Arc<Catalog>>>,
    /// One writer at a time, so two refreshes never share the temporary file.
    writing: tokio::sync::Mutex<()>,
}

impl FileCatalogCache {
    /// A plain cache for individual downloadable sources.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            path: dir.into().join("catalog.json"),
            selection: None,
            current: RwLock::new(None),
            writing: tokio::sync::Mutex::new(()),
        }
    }

    /// A joined cache. Local apps are immediately available and never serialized.
    pub fn with_selection(dir: impl Into<PathBuf>) -> Result<Self, DomainError> {
        let local = Arc::new(Catalog::bundled(super::selection::apps()?));
        Ok(Self {
            selection: Some(local.clone()),
            current: RwLock::new(Some(local)),
            ..Self::new(dir)
        })
    }

    fn publish(&self, catalog: Arc<Catalog>) -> Arc<Catalog> {
        let current = match &self.selection {
            Some(local) => Arc::new(Arc::unwrap_or_clone(catalog).with_selection(local)),
            None => catalog,
        };
        // A poisoned lock still holds a whole Arc: keep going with it.
        *self.current.write().unwrap_or_else(|e| e.into_inner()) = Some(current.clone());
        current
    }
}

#[async_trait]
impl CatalogCache for FileCatalogCache {
    async fn load(&self) -> Result<Option<Arc<Catalog>>, DomainError> {
        let bytes = match tokio::fs::read(&self.path).await {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            // Unreadable is the same as missing: the refresh downloads it again
            // instead of leaving the store empty.
            Err(e) => {
                tracing::warn!(path = %self.path.display(), error = %e, "app catalog cache unreadable, ignored");
                return Ok(None);
            }
        };
        let parsed = tokio::task::spawn_blocking(move || serde_json::from_slice::<FileCatalog>(&bytes))
            .await
            .map_err(|e| DomainError::external(WHAT, e))?;
        let catalog = match parsed {
            Ok(file) if file.format == FORMAT => Arc::new(file.into_catalog()),
            Ok(_) => {
                tracing::info!(path = %self.path.display(), "app catalog cache has an old format, ignored");
                return Ok(None);
            }
            Err(e) => {
                tracing::warn!(path = %self.path.display(), error = %e, "app catalog cache unreadable, ignored");
                return Ok(None);
            }
        };
        if catalog.apps().is_empty() {
            // Its ETag would make every refresh answer "unchanged" and keep the store empty.
            tracing::warn!(path = %self.path.display(), "app catalog cache holds no valid app, ignored");
            return Ok(None);
        }
        Ok(Some(self.publish(catalog)))
    }

    async fn save(&self, catalog: Catalog) -> Result<Arc<Catalog>, DomainError> {
        let catalog = Arc::new(catalog);
        let for_disk = catalog.clone();
        let bytes = tokio::task::spawn_blocking(move || serde_json::to_vec(&FileCatalog::from(&*for_disk)))
            .await
            .map_err(|e| DomainError::external(WHAT, e))?
            .map_err(|e| DomainError::external(WHAT, e))?;
        let _writing = self.writing.lock().await;
        if let Some(dir) = self.path.parent() {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|e| DomainError::external(WHAT, e))?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let mut file = tokio::fs::File::create(&tmp)
            .await
            .map_err(|e| DomainError::external(WHAT, e))?;
        tokio::io::AsyncWriteExt::write_all(&mut file, &bytes)
            .await
            .map_err(|e| DomainError::external(WHAT, e))?;
        file.sync_all()
            .await
            .map_err(|e| DomainError::external(WHAT, e))?;
        drop(file);
        tokio::fs::rename(&tmp, &self.path)
            .await
            .map_err(|e| DomainError::external(WHAT, e))?;
        Ok(self.publish(catalog))
    }

    fn verification(&self, app: &StoreApp) -> Option<&lar_domain::store::StoreVerification> {
        self.selection.as_ref()?;
        super::selection_evidence::lookup(app)
    }

    fn current(&self) -> Option<Arc<Catalog>> {
        self.current.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// On-disk layout of `catalog.json`. Read back through the domain
/// constructors, so a hand-edited file cannot smuggle in a bad id.
#[derive(Serialize, Deserialize)]
struct FileCatalog {
    format: u32,
    fetched_at_unix: u64,
    source_etag: Option<String>,
    apps: Vec<FileApp>,
    categories: Vec<FileCategory>,
    featured: Vec<String>,
    recommended: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct FileApp {
    id: String,
    store_id: String,
    source_app_id: Option<String>,
    name: String,
    tagline: FileText,
    description: FileText,
    release_notes: FileText,
    notes: FileText,
    category: String,
    developer: String,
    author: String,
    icon: String,
    thumbnail: Option<String>,
    screenshots: Vec<String>,
    architectures: Vec<String>,
    main_service: String,
    web_port: Option<u16>,
    web_path: String,
    /// `http` or `https`.
    web_scheme: String,
    version: String,
    updated_at: Option<String>,
    compose: String,
}

#[derive(Serialize, Deserialize)]
struct FileText {
    en: String,
    pt_br: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct FileCategory {
    name: String,
    icon: Option<String>,
}

impl From<&Catalog> for FileCatalog {
    fn from(c: &Catalog) -> Self {
        let text = |t: &LocalizedText| FileText {
            en: t.en.clone(),
            pt_br: t.pt_br.clone(),
        };
        let ids = |ids: &[AppId]| ids.iter().map(ToString::to_string).collect();
        Self {
            format: FORMAT,
            fetched_at_unix: c
                .fetched_at()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            source_etag: c.source_etag().map(str::to_owned),
            apps: c
                .apps()
                .iter()
                .map(|a| FileApp {
                    id: a.id.to_string(),
                    store_id: a.store_id.clone(),
                    source_app_id: a.source_app_id.clone(),
                    name: a.name.clone(),
                    tagline: text(&a.tagline),
                    description: text(&a.description),
                    release_notes: text(&a.release_notes),
                    notes: text(&a.notes),
                    category: a.category.clone(),
                    developer: a.developer.clone(),
                    author: a.author.clone(),
                    icon: a.icon.clone(),
                    thumbnail: a.thumbnail.clone(),
                    screenshots: a.screenshots.clone(),
                    architectures: a.architectures.clone(),
                    main_service: a.main_service.clone(),
                    web_port: a.web_port,
                    web_path: a.web_path.clone(),
                    web_scheme: a.web_scheme.as_str().to_owned(),
                    version: a.version.clone(),
                    updated_at: a.updated_at.clone(),
                    compose: a.compose.clone(),
                })
                .collect(),
            categories: c
                .categories()
                .iter()
                .map(|c| FileCategory {
                    name: c.name.clone(),
                    icon: c.icon.clone(),
                })
                .collect(),
            featured: ids(c.featured()),
            recommended: ids(c.recommended()),
        }
    }
}

impl FileCatalog {
    fn into_catalog(self) -> Catalog {
        let text = |t: FileText| LocalizedText::new(t.en, t.pt_br);
        let ids = |ids: Vec<String>| ids.iter().filter_map(|s| AppId::parse(s).ok()).collect();
        let apps = self
            .apps
            .into_iter()
            .filter_map(|a| {
                Some(StoreApp {
                    id: AppId::parse(&a.id).ok()?,
                    store_id: a.store_id,
                    source_app_id: a.source_app_id,
                    name: a.name,
                    tagline: text(a.tagline),
                    description: text(a.description),
                    release_notes: text(a.release_notes),
                    notes: text(a.notes),
                    category: a.category,
                    developer: a.developer,
                    author: a.author,
                    icon: a.icon,
                    thumbnail: a.thumbnail,
                    screenshots: a.screenshots,
                    architectures: a.architectures,
                    main_service: a.main_service,
                    web_port: a.web_port,
                    web_path: a.web_path,
                    web_scheme: WebScheme::parse(&a.web_scheme).ok()?,
                    version: a.version,
                    updated_at: a.updated_at,
                    compose: a.compose,
                })
            })
            .collect();
        let categories = self
            .categories
            .into_iter()
            .map(|c| StoreCategory {
                name: c.name,
                icon: c.icon,
                count: 0,
            })
            .collect();
        Catalog::new(
            apps,
            categories,
            ids(self.featured),
            ids(self.recommended),
            UNIX_EPOCH + Duration::from_secs(self.fetched_at_unix),
            self.source_etag,
        )
    }
}

#[cfg(test)]
#[path = "file_catalog_cache_tests.rs"]
mod tests;
