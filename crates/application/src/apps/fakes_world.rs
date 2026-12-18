//! A whole fake machine for the job use cases: repository, files, images,
//! Compose, ports and a task runner whose tasks run when the test says so.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::*;
use lar_domain::store::{Catalog, LocalizedText, StoreApp};

use super::fakes::{Engine, Events, Logs};
use super::{AppsRuntime, JobBoard};
use crate::store::fakes::FakeCache;

/// A store entry with version `2.0` that runs anywhere.
pub fn store_app(id: &str, compose: &str) -> StoreApp {
    StoreApp {
        id: AppId::parse(id).unwrap(),
        store_id: "test".into(),
        source_app_id: None,
        name: id.to_uppercase(),
        tagline: LocalizedText::default(),
        description: LocalizedText::default(),
        release_notes: LocalizedText::default(),
        notes: LocalizedText::default(),
        category: "Tools".into(),
        developer: String::new(),
        author: String::new(),
        icon: "https://example.com/i.png".into(),
        thumbnail: None,
        screenshots: vec![],
        architectures: vec![],
        main_service: id.into(),
        web_port: Some(8080),
        web_path: "/".into(),
        web_scheme: Default::default(),
        version: "2.0".into(),
        updated_at: None,
        compose: compose.into(),
    }
}

/// An installed store app at version `1`.
pub fn installed_store_app(id: &str) -> InstalledApp {
    InstalledApp {
        id: AppId::parse(id).unwrap(),
        name: id.into(),
        icon: None,
        web_port: Some(8080),
        web_path: "/".into(),
        web_scheme: Default::default(),
        source: AppSource::Store { store_id: id.into() },
        version: Some("1".into()),
        installed_at: SystemTime::UNIX_EPOCH,
        notes: Default::default(),
    }
}

#[derive(Default)]
pub(super) struct Machine {
    records: HashMap<String, InstalledApp>,
    composes: HashMap<String, String>,
    pub(super) bases: HashMap<String, String>,
    pub(super) originals: HashMap<String, String>,
    pub(super) approvals: HashMap<String, String>,
    pub(super) settings: HashMap<String, AppSettings>,
    pub(super) networks: Vec<String>,
    previous: HashMap<String, String>,
    data: HashSet<String>,
    images: HashSet<String>,
    remote_platforms: HashMap<String, Vec<String>>,
    local_platforms: HashMap<String, String>,
    digests: HashMap<String, (String, String)>,
    labels: HashMap<String, String>,
    users: HashMap<String, String>,
    owned: Vec<(Vec<DataFolder>, bool)>,
    taken: BTreeSet<u16>,
    moved: HashSet<AppId>,
    fail_up: bool,
    fail_pull: Option<String>,
    calls: Vec<String>,
    tasks: Vec<BackgroundTask>,
}

/// The fake machine. Clone it freely: every clone sees the same state.
#[derive(Clone)]
pub struct World {
    m: Arc<Mutex<Machine>>,
    catalog: Arc<FakeCache>,
    board: Arc<JobBoard>,
}

impl World {
    pub fn new(apps: Vec<StoreApp>) -> Self {
        let catalog = Catalog::new(apps, vec![], vec![], vec![], SystemTime::UNIX_EPOCH, None);
        Self {
            m: Arc::default(),
            catalog: Arc::new(FakeCache::with(catalog)),
            board: JobBoard::new(Arc::new(Events::default()), Arc::new(Logs::default())),
        }
    }

    pub fn runtime(&self) -> AppsRuntime {
        let me = Arc::new(self.clone());
        AppsRuntime {
            protection: Default::default(),
            repo: me.clone(),
            settings: me.clone(),
            networks: me.clone(),
            gpu: me.clone(),
            engine: Arc::new(Engine {
                containers: Some(vec![]),
                ..Default::default()
            }),
            images: me.clone(),
            compose: me.clone(),
            files: me.clone(),
            host_ports: me.clone(),
            secrets: me.clone(),
            tasks: me,
            catalog: self.catalog.clone(),
            notifier: None,
            board: self.board.clone(),
            defaults: Arc::new(InstallDefaults {
                arch: "arm64".into(),
                puid: 1000,
                pgid: 1000,
                tz: "UTC".into(),
                files_root: "/files".into(),
            }),
        }
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut Machine) -> T) -> T {
        f(&mut self.m.lock().unwrap())
    }

    pub(super) fn call(&self, text: String) {
        self.with(|m| m.calls.push(text));
    }

    /// Runs every background task started so far (and those they start).
    pub async fn settle(&self) {
        while let Some(task) = self.with(|m| m.tasks.pop()) {
            task.await;
        }
    }

    pub fn interrupt_tasks(&self) {
        drop(self.with(|m| std::mem::take(&mut m.tasks)));
    }

    pub fn taken(&self, ports: &[u16]) {
        self.with(|m| m.taken.extend(ports));
    }
    pub fn registry_platforms(&self, image: &str, platforms: &[&str]) {
        self.with(|m| {
            m.remote_platforms
                .insert(image.into(), platforms.iter().map(|p| (*p).into()).collect());
        });
    }
    pub fn downloaded_platform(&self, image: &str, platform: &str) {
        self.with(|m| m.local_platforms.insert(image.into(), platform.into()));
    }
    pub fn fail_up(&self) {
        self.with(|m| m.fail_up = true);
    }
    pub fn fail_pull(&self, image: &str) {
        self.with(|m| m.fail_pull = Some(image.into()));
    }
    pub fn data_exists(&self, id: &str) {
        self.with(|m| m.data.insert(id.into()));
    }
    pub fn image(&self, name: &str) {
        self.with(|m| m.images.insert(name.into()));
    }
    pub fn previous(&self, id: &str, compose: &str) {
        self.with(|m| m.previous.insert(id.into(), compose.into()));
    }
    pub fn digests(&self, image: &str, local: &str, remote: &str) {
        self.with(|m| m.digests.insert(image.into(), (local.into(), remote.into())));
    }
    pub fn label(&self, image: &str, version: &str) {
        self.with(|m| m.labels.insert(image.into(), version.into()));
    }
    /// Makes `image` run as `user` (`Config.User`).
    pub fn image_user(&self, image: &str, user: &str) {
        self.with(|m| m.users.insert(image.into(), user.into()));
    }
    /// Every `own_data_folders` call: the folders and whether it repaired.
    pub fn owned(&self) -> Vec<(Vec<DataFolder>, bool)> {
        self.with(|m| m.owned.clone())
    }
    pub fn set_version(&self, id: &str, version: &str) {
        self.with(|m| m.records.get_mut(id).unwrap().version = Some(version.into()));
    }

    /// Records `app` as installed from `compose`, with its images present.
    pub fn install(&self, app: InstalledApp, compose: &str) {
        let images = ComposeFile::parse(compose).unwrap().images();
        self.with(|m| {
            m.images.extend(images.into_iter().map(|(_, i)| i.to_string()));
            m.composes.insert(app.id.to_string(), compose.into());
            m.records.insert(app.id.to_string(), app);
        });
    }

    pub fn saved(&self, id: &str) -> Option<InstalledApp> {
        self.with(|m| m.records.get(id).cloned())
    }
    pub fn compose_of(&self, id: &str) -> Option<String> {
        self.with(|m| m.composes.get(id).cloned())
    }
    /// The accepted file's digest, as stored.
    pub fn approval_of(&self, id: &str) -> Option<String> {
        self.with(|m| m.approvals.get(id).cloned())
    }
    pub fn calls(&self) -> Vec<String> {
        self.with(|m| m.calls.clone())
    }
    pub fn last_job(&self) -> Job {
        self.board.list().remove(0)
    }
    /// The text of every line the newest job logged.
    pub fn last_log(&self) -> Vec<String> {
        let id = self.last_job().id;
        let (_, lines) = self.board.log_since(id, 0).unwrap();
        lines.into_iter().map(|l| l.text).collect()
    }
}

#[async_trait]
impl AppRepository for World {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(self.with(|m| m.records.values().cloned().collect()))
    }
    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(self.saved(id.as_str()))
    }
    async fn save(&self, app: &InstalledApp) -> Result<(), DomainError> {
        self.with(|m| m.records.insert(app.id.to_string(), app.clone()));
        Ok(())
    }
    async fn delete(&self, id: &AppId) -> Result<bool, DomainError> {
        Ok(self.with(|m| m.records.remove(id.as_str()).is_some()))
    }
}

#[async_trait]
impl ImageStore for World {
    async fn container_digest(&self, _: &str, _: &str) -> Result<Option<String>, DomainError> {
        Ok(Some(format!("sha256:{}", "a".repeat(64))))
    }
    async fn pull(
        &self,
        image: &ImageRef,
        progress: &(dyn Fn(PullProgress) + Send + Sync),
    ) -> Result<(), DomainError> {
        let name = image.to_string();
        self.call(format!("pull {name}"));
        if self.with(|m| m.fail_pull.as_ref() == Some(&name)) {
            return Err(DomainError::external("docker", "manifest unknown"));
        }
        progress(PullProgress { done: 10, total: 10 });
        self.image(&name);
        // The pull brings the build the registry serves now.
        self.with(|m| {
            if let Some(d) = m.digests.get_mut(&name) {
                d.0 = format!("{}@{}", image.repository, d.1);
            }
        });
        Ok(())
    }
    async fn tag(&self, source: &ImageRef, target: &ImageRef) -> Result<(), DomainError> {
        self.call(format!("tag {source} {target}"));
        self.image(&target.to_string());
        Ok(())
    }
    async fn exists(&self, image: &ImageRef) -> Result<bool, DomainError> {
        Ok(self.with(|m| m.images.contains(&image.to_string())))
    }
    async fn local_image(&self, image: &ImageRef) -> Result<Option<LocalImage>, DomainError> {
        let name = image.to_string();
        Ok(self.with(|m| {
            let digests = match (m.digests.get(&name), &image.digest) {
                (Some(d), _) => vec![d.0.clone()],
                (None, Some(digest)) => vec![format!("{}@{digest}", image.repository)],
                (None, None) if m.images.contains(&name) => vec![],
                (None, None) => return None,
            };
            Some(LocalImage {
                repo_digests: digests,
                version: m.labels.get(&name).cloned(),
                created: None,
                user: m.users.get(&name).cloned(),
                platform: m.local_platforms.get(&name).cloned(),
            })
        }))
    }
    async fn remote_digest(&self, image: &ImageRef) -> Result<String, DomainError> {
        self.with(|m| m.digests.get(&image.to_string()).map(|d| d.1.clone()))
            .ok_or_else(|| DomainError::external("registry", "offline"))
    }
    async fn remote_platforms(&self, image: &ImageRef) -> Result<Vec<String>, DomainError> {
        Ok(self.with(|m| {
            m.remote_platforms
                .get(&image.to_string())
                .cloned()
                .unwrap_or_default()
        }))
    }
}

#[async_trait]
impl ComposeRunner for World {
    async fn up(
        &self,
        project: &ComposeProject,
        _: &Path,
        output: &(dyn Fn(ComposeLine) + Send + Sync),
    ) -> Result<(), DomainError> {
        self.call(format!("up {project}"));
        output(ComposeLine {
            text: format!("Container {project}-web-1  Started"),
            stderr: true,
        });
        match self.with(|m| m.fail_up) {
            true => Err(DomainError::external("docker compose", "container is unhealthy")),
            false => Ok(()),
        }
    }
    async fn down(
        &self,
        project: &ComposeProject,
        _: Option<&Path>,
        volumes: bool,
    ) -> Result<(), DomainError> {
        self.call(format!("down {project}{}", if volumes { " volumes" } else { "" }));
        Ok(())
    }
}

#[async_trait]
impl AppFiles for World {
    async fn private_data_folder(&self, id: &AppId, path: &Path) -> bool {
        path == Path::new(&self.data_dir(id))
    }
    async fn verify_library(&self, folder: &lar_domain::files::RelativePath) -> Result<(), DomainError> {
        AppLibrary::check_folder(folder)
    }

    async fn write_compose(&self, id: &AppId, yaml: &str) -> Result<PathBuf, DomainError> {
        self.with(|m| m.composes.insert(id.to_string(), yaml.into()));
        Ok(self.compose_path(id))
    }
    async fn read_compose(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.compose_of(id.as_str()))
    }
    fn compose_path(&self, id: &AppId) -> PathBuf {
        PathBuf::from(format!("/apps/{id}/docker-compose.yml"))
    }
    async fn write_base(&self, id: &AppId, yaml: &str) -> Result<(), DomainError> {
        self.with(|m| m.bases.insert(id.to_string(), yaml.into()));
        Ok(())
    }
    async fn read_base(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.with(|m| m.bases.get(id.as_str()).cloned()))
    }
    async fn read_approval(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.with(|m| m.approvals.get(id.as_str()).cloned()))
    }
    async fn write_approval(&self, id: &AppId, digest: &str) -> Result<(), DomainError> {
        self.with(|m| m.approvals.insert(id.to_string(), digest.into()));
        Ok(())
    }
    async fn read_original(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.with(|m| m.originals.get(id.as_str()).cloned()))
    }
    async fn write_original(&self, id: &AppId, yaml: Option<&str>) -> Result<(), DomainError> {
        self.with(|m| match yaml {
            Some(yaml) => m.originals.insert(id.to_string(), yaml.into()),
            None => m.originals.remove(id.as_str()),
        });
        Ok(())
    }
    async fn write_previous(&self, id: &AppId, yaml: &str) -> Result<(), DomainError> {
        self.call(format!("save-previous {id}"));
        self.previous(id.as_str(), yaml);
        Ok(())
    }
    async fn read_previous(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.with(|m| m.previous.get(id.as_str()).cloned()))
    }
    async fn active_data(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.with(|m| {
            m.moved
                .contains(id)
                .then(|| "/files/Volumes/SSD/app/data".to_owned())
        }))
    }
    async fn check_data_move(&self, _: &AppId, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
    async fn move_data(&self, id: &AppId, uuid: &str) -> Result<(), DomainError> {
        self.call("copy".into());
        if uuid == "bad" {
            return Err(DomainError::Unavailable("disk"));
        }
        self.with(|m| m.moved.insert(id.clone()));
        Ok(())
    }
    async fn restore_location(&self, id: &AppId) -> Result<(), DomainError> {
        self.with(|m| {
            m.moved.remove(id);
            m.fail_up = false;
        });
        self.call("restore".into());
        Ok(())
    }
    async fn ensure_data_dir(&self, id: &AppId) -> Result<bool, DomainError> {
        Ok(!self.with(|m| m.data.insert(id.to_string())))
    }
    fn data_dir(&self, id: &AppId) -> String {
        format!("/files/AppData/{id}")
    }
    async fn remove_app(&self, id: &AppId) -> Result<(), DomainError> {
        self.call(format!("remove-app {id}"));
        self.with(|m| {
            m.composes.remove(id.as_str());
            m.bases.remove(id.as_str());
            m.originals.remove(id.as_str());
            m.approvals.remove(id.as_str());
        });
        Ok(())
    }
    async fn remove_data(&self, id: &AppId) -> Result<(), DomainError> {
        self.call(format!("remove-data {id}"));
        self.with(|m| m.data.remove(id.as_str()));
        Ok(())
    }
    async fn own_data_folders(
        &self,
        _: &AppId,
        folders: &[DataFolder],
        repair: bool,
    ) -> Result<OwnershipReport, DomainError> {
        self.with(|m| m.owned.push((folders.to_vec(), repair)));
        // Give cancellation tests a point inside the ownership operation.
        tokio::task::yield_now().await;
        let fixed = if repair { folders.len() as u32 } else { 0 };
        Ok(OwnershipReport { created: 0, fixed })
    }
}

#[async_trait]
impl HostPorts for World {
    async fn taken(&self) -> Result<BTreeSet<u16>, DomainError> {
        Ok(self.with(|m| m.taken.clone()))
    }
}

impl TaskRunner for World {
    fn spawn(&self, task: BackgroundTask) {
        self.with(|m| m.tasks.push(task));
    }
}

/// Secrets in tests are a known text, so a test can look for it.
impl lar_domain::apps::SecretSource for World {
    fn new_secret(&self) -> Result<String, DomainError> {
        Ok("generated-secret".into())
    }
}
