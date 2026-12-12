//! A pretend Docker and apps records for the use case tests.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{
    AppFiles, AppId, AppRepository, AppSettings, AppSettingsRepository, AppSource, InstalledApp,
};
use lar_domain::docker_space::{
    AutoClean, AutoCleanStore, DockerImage, DockerInventory, DockerSpace, DockerVolume,
};

use super::{CleanupLock, DockerSpaceDeps};

/// Docker and the apps records in memory. An image whose id ends in
/// `refuse` cannot be removed, like one Docker refuses.
#[derive(Default)]
pub struct World {
    inventory: Mutex<DockerInventory>,
    removed: Mutex<Vec<String>>,
    composes: Mutex<BTreeMap<String, String>>,
    previous: Mutex<BTreeMap<String, String>>,
    settings: Mutex<BTreeMap<String, AppSettings>>,
}

impl World {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn deps(self: &Arc<Self>) -> DockerSpaceDeps {
        DockerSpaceDeps {
            space: self.clone(),
            apps: self.clone(),
            files: self.clone(),
            settings: self.clone(),
            running: Arc::new(CleanupLock::default()),
        }
    }

    pub fn install(&self, id: &str, compose: &str) {
        self.composes.lock().unwrap().insert(id.into(), compose.into());
    }

    pub fn previous(&self, id: &str, compose: &str) {
        self.previous.lock().unwrap().insert(id.into(), compose.into());
    }

    pub fn settings(&self, id: &str, settings: AppSettings) {
        self.settings.lock().unwrap().insert(id.into(), settings);
    }

    /// An image of 100 bytes, 40 of them shared.
    pub fn add_image(&self, id: &str, tags: &[&str]) {
        self.inventory.lock().unwrap().images.push(DockerImage {
            id: id.into(),
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            digests: Vec::new(),
            size: 100,
            shared_size: Some(40),
        });
    }

    pub fn add_volume(&self, name: &str) {
        self.inventory.lock().unwrap().volumes.push(DockerVolume {
            name: name.into(),
            labels: BTreeMap::new(),
            size: Some(10),
        });
    }

    /// `"image sha256:…"`, `"volume x"`… in removal order.
    pub fn removed(&self) -> Vec<String> {
        self.removed.lock().unwrap().clone()
    }

    fn record(&self, what: String) {
        self.removed.lock().unwrap().push(what);
    }
}

#[async_trait]
impl DockerSpace for World {
    async fn inventory(&self) -> Result<DockerInventory, DomainError> {
        Ok(self.inventory.lock().unwrap().clone())
    }
    async fn remove_container(&self, id: &str) -> Result<(), DomainError> {
        self.record(format!("container {id}"));
        Ok(())
    }
    async fn remove_image(&self, image: &DockerImage) -> Result<(), DomainError> {
        if image.id.ends_with("refuse") {
            return Err(DomainError::Conflict("image is in use".into()));
        }
        self.record(format!("image {}", image.id));
        Ok(())
    }
    async fn remove_volume(&self, name: &str) -> Result<(), DomainError> {
        self.record(format!("volume {name}"));
        Ok(())
    }
    async fn prune_build_cache(&self) -> Result<u64, DomainError> {
        self.record("build cache".into());
        Ok(0)
    }
}

#[async_trait]
impl AppRepository for World {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        let ids: Vec<String> = self.composes.lock().unwrap().keys().cloned().collect();
        Ok(ids
            .into_iter()
            .map(|id| InstalledApp {
                id: AppId::parse(&id).unwrap(),
                name: id,
                icon: None,
                web_port: None,
                web_path: "/".into(),
                web_scheme: Default::default(),
                source: AppSource::Custom,
                version: None,
                installed_at: SystemTime::UNIX_EPOCH,
                notes: Default::default(),
            })
            .collect())
    }
    async fn get(&self, _: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        unimplemented!()
    }
    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
        unimplemented!()
    }
}

#[async_trait]
impl AppSettingsRepository for World {
    async fn get(&self, id: &AppId) -> Result<AppSettings, DomainError> {
        Ok(self
            .settings
            .lock()
            .unwrap()
            .get(id.as_str())
            .cloned()
            .unwrap_or_default())
    }
    async fn save(&self, _: &AppId, _: &AppSettings) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn delete(&self, _: &AppId) -> Result<(), DomainError> {
        unimplemented!()
    }
}

#[async_trait]
impl AppFiles for World {
    async fn write_compose(&self, _: &AppId, _: &str) -> Result<PathBuf, DomainError> {
        unimplemented!()
    }
    async fn read_compose(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.composes.lock().unwrap().get(id.as_str()).cloned())
    }
    fn compose_path(&self, _: &AppId) -> PathBuf {
        unimplemented!()
    }
    async fn write_base(&self, _: &AppId, _: &str) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn read_base(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(None)
    }
    async fn read_approval(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(None)
    }
    async fn write_approval(&self, _: &AppId, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
    async fn read_original(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(None)
    }
    async fn write_original(&self, _: &AppId, _: Option<&str>) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn write_previous(&self, _: &AppId, _: &str) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn read_previous(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.previous.lock().unwrap().get(id.as_str()).cloned())
    }
    async fn ensure_data_dir(&self, _: &AppId) -> Result<bool, DomainError> {
        unimplemented!()
    }
    fn data_dir(&self, _: &AppId) -> String {
        unimplemented!()
    }
    async fn remove_app(&self, _: &AppId) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn remove_data(&self, _: &AppId) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn own_data_folders(
        &self,
        _: &AppId,
        _: &[lar_domain::apps::DataFolder],
        _: bool,
    ) -> Result<lar_domain::apps::OwnershipReport, DomainError> {
        unimplemented!()
    }
}

/// The weekly cleanup's state in memory.
#[derive(Default)]
pub struct MemoryAutoClean(Mutex<AutoClean>);

#[async_trait]
impl AutoCleanStore for MemoryAutoClean {
    async fn get(&self) -> Result<AutoClean, DomainError> {
        Ok(*self.0.lock().unwrap())
    }
    async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        self.0.lock().unwrap().enabled = enabled;
        Ok(())
    }
    async fn record_run(&self, at: SystemTime) -> Result<(), DomainError> {
        self.0.lock().unwrap().last_run = Some(at);
        Ok(())
    }
}
