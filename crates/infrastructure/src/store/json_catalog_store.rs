use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::store::{Catalog, CatalogStore, Category, PortProtocol, ServicePort, StoreApp};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

/// The catalog in use, held in memory and saved as `catalog.json` in the store
/// folder (`<LAR_DATA_DIR>/store/`) so the store works offline after a restart.
#[derive(Debug)]
pub struct JsonCatalogStore {
    file: PathBuf,
    current: watch::Sender<Arc<Catalog>>,
}

impl JsonCatalogStore {
    /// Opens the store folder, loading the saved catalog if there is one. A
    /// damaged file is logged and treated as no catalog.
    pub async fn open(dir: &Path) -> Result<Self, DomainError> {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| DomainError::external("store cache", e))?;
        let file = dir.join("catalog.json");
        let catalog = match tokio::fs::read(&file).await {
            Ok(bytes) => serde_json::from_slice::<CatalogFile>(&bytes)
                .map_err(|e| e.to_string())
                .and_then(CatalogFile::into_catalog)
                .unwrap_or_else(|e| {
                    tracing::warn!(error = %e, "saved store catalog ignored");
                    Catalog::default()
                }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Catalog::default(),
            Err(e) => return Err(DomainError::external("store cache", e)),
        };
        Ok(Self {
            file,
            current: watch::Sender::new(Arc::new(catalog)),
        })
    }
}

#[async_trait]
impl CatalogStore for JsonCatalogStore {
    fn current(&self) -> Arc<Catalog> {
        self.current.borrow().clone()
    }

    async fn replace(&self, catalog: Catalog) -> Result<(), DomainError> {
        let json = serde_json::to_vec(&CatalogFile::from(&catalog))
            .map_err(|e| DomainError::external("store cache", e))?;
        // Write next to the file and rename, so a crash never leaves half a catalog.
        let temp = self.file.with_extension("json.tmp");
        let io = |e: std::io::Error| DomainError::external("store cache", e);
        tokio::fs::write(&temp, json).await.map_err(io)?;
        tokio::fs::rename(&temp, &self.file).await.map_err(io)?;
        self.current.send_replace(Arc::new(catalog));
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct CatalogFile {
    refreshed_at: Option<i64>,
    categories: Vec<CategoryRow>,
    apps: Vec<AppRow>,
}

#[derive(Serialize, Deserialize)]
struct CategoryRow {
    name: String,
    icon: String,
    description: String,
}

#[derive(Serialize, Deserialize)]
struct AppRow {
    id: String,
    name: String,
    tagline: String,
    description: String,
    category: String,
    developer: String,
    icon: String,
    screenshots: Vec<String>,
    architectures: Vec<String>,
    main_service: String,
    web_port: Option<u16>,
    web_path: String,
    version: String,
    ports: Vec<PortRow>,
    compose: String,
}

#[derive(Serialize, Deserialize)]
struct PortRow {
    service: String,
    published: u16,
    target: u16,
    udp: bool,
}

impl From<&Catalog> for CatalogFile {
    fn from(c: &Catalog) -> Self {
        Self {
            refreshed_at: c.refreshed_at,
            categories: c
                .categories
                .iter()
                .map(|c| CategoryRow {
                    name: c.name.clone(),
                    icon: c.icon.clone(),
                    description: c.description.clone(),
                })
                .collect(),
            apps: c.apps.iter().map(AppRow::from).collect(),
        }
    }
}

impl From<&StoreApp> for AppRow {
    fn from(a: &StoreApp) -> Self {
        Self {
            id: a.id.as_str().to_owned(),
            name: a.name.clone(),
            tagline: a.tagline.clone(),
            description: a.description.clone(),
            category: a.category.clone(),
            developer: a.developer.clone(),
            icon: a.icon.clone(),
            screenshots: a.screenshots.clone(),
            architectures: a.architectures.clone(),
            main_service: a.main_service.clone(),
            web_port: a.web_port,
            web_path: a.web_path.clone(),
            version: a.version.clone(),
            ports: a
                .ports
                .iter()
                .map(|p| PortRow {
                    service: p.service.clone(),
                    published: p.published,
                    target: p.target,
                    udp: p.protocol == PortProtocol::Udp,
                })
                .collect(),
            compose: a.compose.to_string(),
        }
    }
}

impl CatalogFile {
    fn into_catalog(self) -> Result<Catalog, String> {
        let apps = self
            .apps
            .into_iter()
            .map(|a| {
                Ok(StoreApp {
                    id: AppId::parse(&a.id).map_err(|e| e.to_string())?,
                    name: a.name,
                    tagline: a.tagline,
                    description: a.description,
                    category: a.category,
                    developer: a.developer,
                    icon: a.icon,
                    screenshots: a.screenshots,
                    architectures: a.architectures,
                    main_service: a.main_service,
                    web_port: a.web_port,
                    web_path: a.web_path,
                    version: a.version,
                    ports: a
                        .ports
                        .into_iter()
                        .map(|p| ServicePort {
                            service: p.service,
                            published: p.published,
                            target: p.target,
                            protocol: if p.udp {
                                PortProtocol::Udp
                            } else {
                                PortProtocol::Tcp
                            },
                        })
                        .collect(),
                    compose: Arc::from(a.compose),
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Catalog {
            apps,
            categories: self
                .categories
                .into_iter()
                .map(|c| Category {
                    name: c.name,
                    icon: c.icon,
                    description: c.description,
                })
                .collect(),
            refreshed_at: self.refreshed_at,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::store::casaos_compose::parse_app;

    fn catalog() -> Catalog {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/casaos-store/Apps/Syncthing/docker-compose.yml"
        ))
        .unwrap();
        Catalog {
            apps: vec![parse_app("Syncthing", &text).unwrap()],
            categories: vec![Category {
                name: "Media".into(),
                icon: "play".into(),
                description: "Media apps".into(),
            }],
            refreshed_at: Some(42),
        }
    }

    #[tokio::test]
    async fn starts_empty_then_keeps_catalogs_across_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonCatalogStore::open(dir.path()).await.unwrap();
        assert!(store.current().apps.is_empty());

        store.replace(catalog()).await.unwrap();
        assert_eq!(*store.current(), catalog());

        let reopened = JsonCatalogStore::open(dir.path()).await.unwrap();
        assert_eq!(*reopened.current(), catalog());
    }

    #[tokio::test]
    async fn damaged_file_reads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("catalog.json"), b"{not json").unwrap();
        let store = JsonCatalogStore::open(dir.path()).await.unwrap();
        assert!(store.current().apps.is_empty());
    }
}
