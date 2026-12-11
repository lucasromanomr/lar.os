use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::store::{
    AppId, Catalog, CatalogCache, CatalogSource, LocalizedText, StoreApp, StoreCategory,
};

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

/// Jellyfin and Plex (Media), Pi-hole (Networking, amd64 only), Ação (Tools, no date).
pub fn catalog(etag: &str) -> Catalog {
    Catalog::new(
        vec![
            dated(app("plex", "Plex", "Media", &["amd64", "arm64"]), "2026-12-01"),
            dated(
                app("jellyfin", "Jellyfin", "Media", &["amd64", "arm64"]),
                "2026-11-02",
            ),
            dated(app("pihole", "Pi-hole", "Networking", &["amd64"]), "2026-11-02"),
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

/// Answers every fetch with a clone of `reply`, remembering the etag it was asked with.
pub struct FakeSource {
    pub reply: Result<Option<String>, &'static str>,
    pub asked_with: Mutex<Vec<Option<String>>>,
    /// Fetches running right now, and the most ever at once.
    pub in_flight: std::sync::atomic::AtomicUsize,
    pub max_parallel: std::sync::atomic::AtomicUsize,
}

impl FakeSource {
    /// `Ok(Some(etag))`: a new catalog with that etag; `Ok(None)`: unchanged; `Err`: failure.
    pub fn new(reply: Result<Option<&str>, &'static str>) -> Self {
        Self {
            reply: reply.map(|e| e.map(str::to_owned)),
            asked_with: Mutex::default(),
            in_flight: Default::default(),
            max_parallel: Default::default(),
        }
    }
}

#[async_trait]
impl CatalogSource for FakeSource {
    async fn fetch(&self, etag: Option<&str>) -> Result<Option<Catalog>, DomainError> {
        use std::sync::atomic::Ordering::SeqCst;
        self.asked_with.lock().unwrap().push(etag.map(str::to_owned));
        let now = self.in_flight.fetch_add(1, SeqCst) + 1;
        self.max_parallel.fetch_max(now, SeqCst);
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        self.in_flight.fetch_sub(1, SeqCst);
        match &self.reply {
            Ok(Some(new_etag)) => Ok(Some(catalog(new_etag))),
            Ok(None) => Ok(None),
            Err(e) => Err(DomainError::external("catalog download", e)),
        }
    }
}
