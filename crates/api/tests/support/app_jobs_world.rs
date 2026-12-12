//! A pretend machine for the app job routes: every port of `AppsRuntime` in
//! one struct, with just enough behavior for HTTP-level tests.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use futures_util::stream;
use lar_application::apps::{AppsRuntime, JobBoard};
use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, AppEvent, AppEvents, AppFiles, AppId, AppRepository, BackgroundTask, ComposeLine,
    ComposeProject, ComposeRunner, ContainerAction, ContainerEngine, ContainerEvent, ContainerEvents,
    ContainerUsage, EventStream, HostPorts, ImageRef, ImageStore, InstallDefaults, InstalledApp, JobLogEvent,
    JobLogFeed, LocalImage, LogLines, LogQuery, PullProgress, TaskRunner,
};
use lar_domain::store::{Catalog, CatalogCache, LocalizedText, StoreApp};
use tokio::sync::broadcast;

pub const STORE_COMPOSE: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n    environment: {TOKEN: '', MODE: fast}\n";

/// Installed apps, ports in use, the compose files written and the jobs queued.
pub struct World {
    pub apps: Mutex<Vec<InstalledApp>>,
    pub taken: Mutex<BTreeSet<u16>>,
    pub previous: Mutex<Option<String>>,
    pub tasks: Mutex<Vec<BackgroundTask>>,
    pub settings: Mutex<lar_domain::apps::AppSettings>,
    pub image_platforms: Mutex<Vec<String>>,
    /// The original compose file (`docker-compose.base.yml`) and the store's copy kept aside.
    pub base: Mutex<Option<String>>,
    pub original: Mutex<Option<String>>,
    catalog: Arc<Catalog>,
    events: broadcast::Sender<AppEvent>,
    logs: broadcast::Sender<JobLogEvent>,
}

impl World {
    pub fn new() -> Arc<Self> {
        let app = StoreApp {
            id: AppId::parse("web").unwrap(),
            store_id: "test".into(),
            source_app_id: None,
            name: "Web".into(),
            tagline: LocalizedText::default(),
            description: LocalizedText::default(),
            release_notes: LocalizedText::default(),
            notes: LocalizedText::new("Password: `admin`", Some("Senha: `admin`".into())),
            category: "Tools".into(),
            developer: String::new(),
            author: String::new(),
            icon: String::new(),
            thumbnail: None,
            screenshots: vec![],
            architectures: vec![],
            main_service: "web".into(),
            web_port: Some(8080),
            web_path: "/".into(),
            web_scheme: Default::default(),
            version: "2.0".into(),
            updated_at: None,
            compose: STORE_COMPOSE.into(),
        };
        let catalog = Catalog::new(vec![app], vec![], vec![], vec![], SystemTime::UNIX_EPOCH, None);
        Arc::new(Self {
            apps: Mutex::default(),
            taken: Mutex::default(),
            previous: Mutex::default(),
            tasks: Mutex::default(),
            settings: Mutex::default(),
            image_platforms: Mutex::default(),
            base: Mutex::default(),
            original: Mutex::default(),
            catalog: Arc::new(catalog),
            events: broadcast::channel(64).0,
            logs: broadcast::channel(256).0,
        })
    }

    pub fn runtime(self: &Arc<Self>) -> AppsRuntime {
        AppsRuntime {
            protection: Default::default(),
            repo: self.clone(),
            settings: self.clone(),
            networks: self.clone(),
            gpu: self.clone(),
            engine: self.clone(),
            images: self.clone(),
            compose: self.clone(),
            files: self.clone(),
            host_ports: self.clone(),
            tasks: self.clone(),
            secrets: self.clone(),
            catalog: self.clone(),
            notifier: None,
            board: JobBoard::new(self.clone(), self.clone()),
            defaults: Arc::new(InstallDefaults {
                arch: "arm64".into(),
                puid: 1000,
                pgid: 1000,
                tz: "UTC".into(),
                files_root: "/files".into(),
            }),
        }
    }

    /// Records `id` as an installed custom app.
    pub fn install(&self, id: &str) {
        self.apps.lock().unwrap().push(InstalledApp {
            id: AppId::parse(id).unwrap(),
            name: id.into(),
            icon: None,
            web_port: None,
            web_path: "/".into(),
            web_scheme: Default::default(),
            source: lar_domain::apps::AppSource::Custom,
            version: Some("1".into()),
            installed_at: SystemTime::UNIX_EPOCH,
            notes: Default::default(),
        });
    }
}

#[async_trait]
impl AppRepository for World {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(self.apps.lock().unwrap().clone())
    }
    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(self.list().await?.into_iter().find(|a| &a.id == id))
    }
    async fn save(&self, app: &InstalledApp) -> Result<(), DomainError> {
        self.apps.lock().unwrap().push(app.clone());
        Ok(())
    }
    async fn delete(&self, id: &AppId) -> Result<bool, DomainError> {
        let mut apps = self.apps.lock().unwrap();
        let before = apps.len();
        apps.retain(|a| &a.id != id);
        Ok(apps.len() < before)
    }
}

#[async_trait]
impl ContainerEngine for World {
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        Ok(vec![])
    }
    async fn control(&self, _: &ComposeProject, _: ContainerAction) -> Result<(), DomainError> {
        Ok(())
    }
    async fn logs(&self, _: &ComposeProject, _: LogQuery) -> Result<LogLines, DomainError> {
        Ok(LogLines::new(stream::empty()))
    }
    async fn stats(&self, _: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError> {
        Ok(vec![])
    }
}

#[async_trait]
impl ImageStore for World {
    async fn pull(&self, _: &ImageRef, _: &(dyn Fn(PullProgress) + Send + Sync)) -> Result<(), DomainError> {
        Ok(())
    }
    async fn tag(&self, _: &ImageRef, _: &ImageRef) -> Result<(), DomainError> {
        Ok(())
    }
    async fn exists(&self, _: &ImageRef) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn local_image(&self, image: &ImageRef) -> Result<Option<LocalImage>, DomainError> {
        Ok(Some(LocalImage {
            repo_digests: vec![format!("{}@sha256:1", image.repository)],
            ..LocalImage::default()
        }))
    }
    async fn remote_digest(&self, _: &ImageRef) -> Result<String, DomainError> {
        Ok("sha256:1".into())
    }
    async fn remote_platforms(&self, _: &ImageRef) -> Result<Vec<String>, DomainError> {
        Ok(self.image_platforms.lock().unwrap().clone())
    }
}

#[async_trait]
impl ComposeRunner for World {
    async fn up(
        &self,
        _: &ComposeProject,
        _: &Path,
        output: &(dyn Fn(ComposeLine) + Send + Sync),
    ) -> Result<(), DomainError> {
        output(ComposeLine {
            text: "Container web  Started".into(),
            stderr: true,
        });
        Ok(())
    }
    async fn down(&self, _: &ComposeProject, _: Option<&Path>, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl AppFiles for World {
    async fn verify_library(&self, folder: &lar_domain::files::RelativePath) -> Result<(), DomainError> {
        lar_domain::apps::AppLibrary::check_folder(folder)
    }

    async fn write_compose(&self, id: &AppId, _: &str) -> Result<PathBuf, DomainError> {
        Ok(self.compose_path(id))
    }
    async fn read_compose(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(Some(STORE_COMPOSE.into()))
    }
    fn compose_path(&self, id: &AppId) -> PathBuf {
        PathBuf::from(format!("/apps/{id}/docker-compose.yml"))
    }
    async fn write_base(&self, _: &AppId, yaml: &str) -> Result<(), DomainError> {
        *self.base.lock().unwrap() = Some(yaml.to_owned());
        Ok(())
    }
    async fn read_base(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.base.lock().unwrap().clone())
    }
    async fn read_approval(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(None)
    }
    async fn write_approval(&self, _: &AppId, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
    async fn read_original(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.original.lock().unwrap().clone())
    }
    async fn write_original(&self, _: &AppId, yaml: Option<&str>) -> Result<(), DomainError> {
        *self.original.lock().unwrap() = yaml.map(str::to_owned);
        Ok(())
    }
    async fn write_previous(&self, _: &AppId, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
    async fn read_previous(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(self.previous.lock().unwrap().clone())
    }
    async fn ensure_data_dir(&self, _: &AppId) -> Result<bool, DomainError> {
        Ok(false)
    }
    fn data_dir(&self, id: &AppId) -> String {
        format!("/files/AppData/{id}")
    }
    async fn remove_app(&self, _: &AppId) -> Result<(), DomainError> {
        Ok(())
    }
    async fn remove_data(&self, _: &AppId) -> Result<(), DomainError> {
        Ok(())
    }
    async fn own_data_folders(
        &self,
        _: &AppId,
        folders: &[lar_domain::apps::DataFolder],
        _: bool,
    ) -> Result<lar_domain::apps::OwnershipReport, DomainError> {
        Ok(lar_domain::apps::OwnershipReport {
            created: 0,
            fixed: folders.len() as u32,
        })
    }
}

#[async_trait]
impl HostPorts for World {
    async fn taken(&self) -> Result<BTreeSet<u16>, DomainError> {
        Ok(self.taken.lock().unwrap().clone())
    }
}

/// Keeps tasks without running them: their jobs stay queued.
impl TaskRunner for World {
    fn spawn(&self, task: BackgroundTask) {
        self.tasks.lock().unwrap().push(task);
    }
}

#[async_trait]
impl CatalogCache for World {
    async fn load(&self) -> Result<Option<Arc<Catalog>>, DomainError> {
        Ok(Some(self.catalog.clone()))
    }
    async fn save(&self, _: Catalog) -> Result<Arc<Catalog>, DomainError> {
        Err(DomainError::Invalid("read only".into()))
    }
    fn current(&self) -> Option<Arc<Catalog>> {
        Some(self.catalog.clone())
    }
}

impl AppEvents for World {
    fn publish(&self, event: AppEvent) {
        let _ = self.events.send(event);
    }
    fn subscribe(&self) -> EventStream<AppEvent> {
        let rx = self.events.subscribe();
        EventStream::new(stream::unfold(rx, |mut rx| async move {
            rx.recv().await.ok().map(|e| (e, rx))
        }))
    }
}

impl JobLogFeed for World {
    fn publish(&self, event: JobLogEvent) {
        let _ = self.logs.send(event);
    }
    fn subscribe(&self) -> EventStream<JobLogEvent> {
        let rx = self.logs.subscribe();
        EventStream::new(stream::unfold(rx, |mut rx| async move {
            rx.recv().await.ok().map(|e| (e, rx))
        }))
    }
}

#[async_trait]
impl ContainerEvents for World {
    async fn container_events(&self) -> Result<EventStream<ContainerEvent>, DomainError> {
        Ok(EventStream::new(stream::empty()))
    }
}

impl lar_domain::apps::SecretSource for World {
    fn new_secret(&self) -> Result<String, DomainError> {
        Ok("generated-secret".into())
    }
}
