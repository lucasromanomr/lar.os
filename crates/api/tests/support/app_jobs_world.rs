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
    AppContainer, AppEvent, AppEvents, AppFiles, AppId, AppRepository, BackgroundTask, ComposeProject,
    ComposeRunner, ContainerAction, ContainerEngine, ContainerEvent, ContainerEvents, ContainerUsage,
    EventStream, HostPorts, ImageRef, ImageStore, InstallDefaults, InstalledApp, LogLines, LogQuery,
    PullProgress, TaskRunner,
};
use lar_domain::store::{Catalog, CatalogCache, LocalizedText, StoreApp};
use tokio::sync::broadcast;

pub const STORE_COMPOSE: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n";

/// Installed apps, ports in use, the compose files written and the jobs queued.
pub struct World {
    pub apps: Mutex<Vec<InstalledApp>>,
    pub taken: Mutex<BTreeSet<u16>>,
    pub previous: Mutex<Option<String>>,
    pub tasks: Mutex<Vec<BackgroundTask>>,
    pub settings: Mutex<lar_domain::apps::AppSettings>,
    catalog: Arc<Catalog>,
    events: broadcast::Sender<AppEvent>,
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
            catalog: Arc::new(catalog),
            events: broadcast::channel(64).0,
        })
    }

    pub fn runtime(self: &Arc<Self>) -> AppsRuntime {
        AppsRuntime {
            repo: self.clone(),
            settings: self.clone(),
            networks: self.clone(),
            engine: self.clone(),
            images: self.clone(),
            compose: self.clone(),
            files: self.clone(),
            host_ports: self.clone(),
            tasks: self.clone(),
            catalog: self.clone(),
            board: JobBoard::new(self.clone()),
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
            source: lar_domain::apps::AppSource::Custom,
            version: Some("1".into()),
            installed_at: SystemTime::UNIX_EPOCH,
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
    async fn local_digests(&self, _: &ImageRef) -> Result<Vec<String>, DomainError> {
        Ok(vec![])
    }
    async fn remote_digest(&self, _: &ImageRef) -> Result<String, DomainError> {
        Ok("sha256:1".into())
    }
}

#[async_trait]
impl ComposeRunner for World {
    async fn up(&self, _: &ComposeProject, _: &Path) -> Result<(), DomainError> {
        Ok(())
    }
    async fn down(&self, _: &ComposeProject, _: Option<&Path>, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl AppFiles for World {
    async fn write_compose(&self, id: &AppId, _: &str) -> Result<PathBuf, DomainError> {
        Ok(self.compose_path(id))
    }
    async fn read_compose(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(Some(STORE_COMPOSE.into()))
    }
    fn compose_path(&self, id: &AppId) -> PathBuf {
        PathBuf::from(format!("/apps/{id}/docker-compose.yml"))
    }
    async fn write_base(&self, _: &AppId, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
    async fn read_base(&self, _: &AppId) -> Result<Option<String>, DomainError> {
        Ok(None)
    }
    async fn save_previous(&self, _: &AppId) -> Result<(), DomainError> {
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

#[async_trait]
impl ContainerEvents for World {
    async fn container_events(&self) -> Result<EventStream<ContainerEvent>, DomainError> {
        Ok(EventStream::new(stream::empty()))
    }
}

/// Custom sources answered from fixed text: the routes' mapping is what is tested.
#[async_trait]
impl lar_domain::apps::ComposeSources for World {
    async fn fetch(&self, url: &lar_domain::apps::ComposeUrl) -> Result<String, DomainError> {
        match url.as_str() {
            "https://example.com/app.yml" => Ok(STORE_COMPOSE.into()),
            _ => Err(DomainError::Unavailable("the file could not be downloaded")),
        }
    }

    fn convert_docker_run(&self, command: &str) -> Result<lar_domain::apps::ConvertedCompose, DomainError> {
        if command.contains("--bogus") {
            return Err(DomainError::Invalid("unsupported options: --bogus".into()));
        }
        Ok(lar_domain::apps::ConvertedCompose {
            compose: "services:\n  demo:\n    image: busybox\n    privileged: true\n    ports: ['9000:80']\n"
                .into(),
            name: Some("demo".into()),
            warnings: vec!["--rm is ignored".into()],
        })
    }

    fn convert_form(
        &self,
        form: &lar_domain::apps::AppForm,
    ) -> Result<lar_domain::apps::ConvertedCompose, DomainError> {
        Ok(lar_domain::apps::ConvertedCompose {
            compose: format!("services:\n  {}:\n    image: {}\n", form.name, form.image),
            name: None,
            warnings: vec![],
        })
    }
}
