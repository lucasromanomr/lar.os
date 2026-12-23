//! Snapshot fixtures for the API crates, with atomic preferences and a ticket revision.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository};
use lar_domain::cloudflare::{
    AppAddressChange, AppAddressNames, AppAddressSettings, AppAddressSnapshot, AppAddressStore,
    PublicationStore,
};
use lar_domain::gateway::RouteRepository;
use tokio::sync::Notify;

#[derive(Default)]
pub struct SnapshotPause {
    pub captured: Notify,
    pub resume: Notify,
}

pub struct Names {
    settings: Arc<dyn AppAddressStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    apps: Arc<dyn AppRepository>,
    local: Mutex<AppAddressSnapshot>,
    snapshots: AtomicUsize,
    fail_revision: AtomicBool,
    pause: Mutex<Option<Arc<SnapshotPause>>>,
}

impl Names {
    pub fn new(
        settings: Arc<dyn AppAddressStore>,
        publications: Arc<dyn PublicationStore>,
        routes: Arc<dyn RouteRepository>,
        apps: Arc<dyn AppRepository>,
    ) -> Self {
        Self {
            settings,
            publications,
            routes,
            apps,
            local: Mutex::default(),
            snapshots: AtomicUsize::default(),
            fail_revision: AtomicBool::default(),
            pause: Mutex::default(),
        }
    }

    pub fn bump_revision(&self) {
        self.local.lock().unwrap().revision += 1;
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.load(Ordering::Relaxed)
    }

    pub fn fail_revision(&self) {
        self.fail_revision.store(true, Ordering::Relaxed);
    }

    pub fn pause_next_snapshot(&self) -> Arc<SnapshotPause> {
        let pause = Arc::new(SnapshotPause::default());
        *self.pause.lock().unwrap() = Some(Arc::clone(&pause));
        pause
    }
}

#[async_trait]
impl AppAddressNames for Names {
    async fn revision(&self) -> Result<i64, DomainError> {
        if self.fail_revision.load(Ordering::Relaxed) {
            return Err(DomainError::Unavailable("fixture revision"));
        }
        Ok(self.local.lock().unwrap().revision)
    }

    async fn snapshot(&self) -> Result<AppAddressSnapshot, DomainError> {
        self.snapshots.fetch_add(1, Ordering::Relaxed);
        let settings = self.settings.load().await?;
        let publications = self.publications.list().await?;
        let routes = self.routes.list().await?;
        let apps = self.apps.list().await?;
        let snapshot = {
            let local = self.local.lock().unwrap();
            AppAddressSnapshot {
                revision: local.revision,
                names: local.names.clone(),
                settings,
                publications,
                routes,
                apps,
            }
        };
        let pause = self.pause.lock().unwrap().take();
        if let Some(pause) = pause {
            pause.captured.notify_one();
            pause.resume.notified().await;
        }
        Ok(snapshot)
    }

    async fn change(
        &self,
        app: &AppId,
        change: &AppAddressChange,
        expected: Option<&AppAddressSettings>,
        port: u16,
    ) -> Result<(), DomainError> {
        let snapshot = self.snapshot().await?;
        snapshot.validate(app, change, port)?;
        if expected.is_some_and(|settings| snapshot.settings.as_ref() != Some(settings)) {
            return Err(DomainError::conflict(
                "app_address_scope_changed",
                "the app addresses changed, try again",
            ));
        }
        let mut local = self.local.lock().unwrap();
        let previous = local.names.get(app).cloned().unwrap_or_default();
        let next = change.apply(&previous);
        if previous != next {
            local.names.insert(app.clone(), next);
            local.revision += 1;
        }
        Ok(())
    }
}
