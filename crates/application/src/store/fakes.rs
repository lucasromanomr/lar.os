use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::store::{AppId, Catalog, CatalogCache, LocalizedText, StoreApp, StoreCategory};

pub fn app(id: &str, name: &str, category: &str, archs: &[&str]) -> StoreApp {
    StoreApp {
        id: AppId::parse(id).unwrap(),
        store_id: "test".into(),
        source_app_id: None,
        name: name.into(),
        tagline: LocalizedText::new(format!("{name} tagline"), Some(format!("{name} em português"))),
        description: LocalizedText::default(),
        release_notes: LocalizedText::default(),
        notes: LocalizedText::default(),
        category: category.into(),
        developer: format!("{name} devs"),
        author: String::new(),
        icon: String::new(),
        thumbnail: None,
        screenshots: vec![],
        architectures: archs.iter().map(|a| (*a).to_owned()).collect(),
        main_service: id.into(),
        web_port: Some(8080),
        web_path: "/".into(),
        web_scheme: Default::default(),
        version: "1.0".into(),
        updated_at: None,
        compose: "services: {}".into(),
    }
}

pub fn id(s: &str) -> AppId {
    AppId::parse(s).unwrap()
}

fn dated(mut app: StoreApp, updated_at: &str) -> StoreApp {
    app.updated_at = Some(updated_at.into());
    app
}

fn host_network(mut app: StoreApp) -> StoreApp {
    app.compose = "services:\n  pihole:\n    image: pihole\n    network_mode: host\n".into();
    app
}

/// Jellyfin and Plex (Media), Pi-hole (Networking, amd64 only, host network), Ação (Tools, no date).
pub fn catalog(etag: &str) -> Catalog {
    Catalog::new(
        vec![
            dated(app("plex", "Plex", "Media", &["amd64", "arm64"]), "2026-12-01"),
            dated(
                app("jellyfin", "Jellyfin", "Media", &["amd64", "arm64"]),
                "2026-11-02",
            ),
            dated(
                host_network(app("pihole", "Pi-hole", "Networking", &["amd64"])),
                "2026-11-02",
            ),
            app("acao", "Ação", "Tools", &[]),
        ],
        vec![
            StoreCategory {
                name: "Networking".into(),
                icon: Some("lan".into()),
                count: 0,
            },
            StoreCategory {
                name: "Media".into(),
                icon: Some("play".into()),
                count: 0,
            },
        ],
        vec![id("pihole"), id("jellyfin")],
        vec![id("acao")],
        SystemTime::UNIX_EPOCH,
        Some(etag.into()),
    )
}

/// In-memory cache; `on_disk` is what `load` finds.
#[derive(Default)]
pub struct FakeCache {
    pub on_disk: Mutex<Option<Arc<Catalog>>>,
    pub memory: Mutex<Option<Arc<Catalog>>>,
    pub fail_save: bool,
}

impl FakeCache {
    pub fn with(catalog: Catalog) -> Self {
        let c = Arc::new(catalog);
        Self {
            on_disk: Mutex::new(Some(c.clone())),
            memory: Mutex::new(Some(c)),
            fail_save: false,
        }
    }
}

#[async_trait]
impl CatalogCache for FakeCache {
    async fn load(&self) -> Result<Option<Arc<Catalog>>, DomainError> {
        let disk = self.on_disk.lock().unwrap().clone();
        *self.memory.lock().unwrap() = disk.clone();
        Ok(disk)
    }

    async fn save(&self, catalog: Catalog) -> Result<Arc<Catalog>, DomainError> {
        if self.fail_save {
            return Err(DomainError::external("disk", "full"));
        }
        let c = Arc::new(catalog);
        *self.on_disk.lock().unwrap() = Some(c.clone());
        *self.memory.lock().unwrap() = Some(c.clone());
        Ok(c)
    }

    fn current(&self) -> Option<Arc<Catalog>> {
        self.memory.lock().unwrap().clone()
    }
}
