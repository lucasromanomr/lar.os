//! Everything the install, update and remove jobs share, and the steps they
//! have in common.

use std::collections::BTreeSet;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppFiles, AppId, AppNetwork, AppNetworks, AppRepository, AppSettings, AppSettingsRepository, ComposeFile,
    ComposeRunner, ContainerEngine, GpuDevices, GpuMode, GpuProbe, HostPorts, ImageRef, ImageStore,
    InstallDefaults, JobPhase, SHARED_NETWORK, TaskRunner,
};
use lar_domain::store::{CatalogCache, StoreApp};

use super::JobHandle;
use super::job_board::JobBoard;

/// The ports and settings app jobs work with, built once by the server.
#[derive(Clone)]
pub struct AppsRuntime {
    pub repo: Arc<dyn AppRepository>,
    pub settings: Arc<dyn AppSettingsRepository>,
    pub networks: Arc<dyn AppNetworks>,
    pub gpu: Arc<dyn GpuProbe>,
    pub engine: Arc<dyn ContainerEngine>,
    pub images: Arc<dyn ImageStore>,
    pub compose: Arc<dyn ComposeRunner>,
    pub files: Arc<dyn AppFiles>,
    pub host_ports: Arc<dyn HostPorts>,
    pub tasks: Arc<dyn TaskRunner>,
    pub catalog: Arc<dyn CatalogCache>,
    pub board: Arc<JobBoard>,
    pub defaults: Arc<InstallDefaults>,
}

impl std::fmt::Debug for AppsRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppsRuntime").finish_non_exhaustive()
    }
}

/// What a started job answers right away; its progress follows on the event feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobTicket {
    pub job_id: lar_domain::apps::JobId,
    pub app_id: AppId,
}

impl AppsRuntime {
    /// A store app by id, or `NotFound`.
    pub(super) fn store_app(&self, id: &AppId) -> Result<Arc<StoreApp>, DomainError> {
        self.catalog
            .current()
            .and_then(|c| c.app(id).cloned())
            .ok_or_else(|| DomainError::NotFound(format!("store app {id}")))
    }

    /// Fails with `Conflict` when an app with this id is already installed.
    pub(super) async fn require_new(&self, id: &AppId) -> Result<(), DomainError> {
        match self.repo.get(id).await? {
            Some(_) => Err(DomainError::conflict(
                "app_already_installed",
                format!("{id} is already installed"),
            )
            .with("app", id)),
            None => Ok(()),
        }
    }

    /// Host ports in use: listening sockets plus ports containers publish.
    pub(super) async fn taken_ports(&self) -> Result<BTreeSet<u16>, DomainError> {
        let mut taken = self.host_ports.taken().await?;
        match self.engine.list_containers().await {
            Ok(containers) => taken.extend(
                containers
                    .iter()
                    .flat_map(|c| c.ports.iter().map(|p| p.host_port)),
            ),
            Err(DomainError::Unavailable(_)) => {}
            Err(e) => return Err(e),
        }
        Ok(taken)
    }

    /// Runs `work` in the background and ends `job` with its outcome.
    pub(super) fn run<F>(&self, job: JobHandle, work: impl FnOnce(Self, Arc<JobHandle>) -> F + Send + 'static)
    where
        F: Future<Output = Result<(), DomainError>> + Send + 'static,
    {
        let rt = self.clone();
        self.tasks.spawn(Box::pin(async move {
            let job = Arc::new(job);
            let outcome = work(rt, job.clone()).await;
            if let Err(e) = &outcome {
                tracing::warn!(app = %job.app(), error = %e, "app job failed");
            }
            match Arc::try_unwrap(job) {
                Ok(job) => job.finish(outcome),
                // The work kept a clone alive: the handle's drop marks the job failed.
                Err(_) => tracing::error!("app job handle still shared at the end"),
            }
        }));
    }

    /// Pulls every image of `file`, reporting progress on `job`. Images are
    /// pulled one after the other; the engine also limits pulls server-wide.
    pub(super) async fn pull_all(&self, job: &JobHandle, file: &ComposeFile) -> Result<(), DomainError> {
        let mut images: Vec<ImageRef> = file.images().into_iter().map(|(_, image)| image).collect();
        images.dedup();
        self.pull(job, images).await
    }

    /// Pulls only the images of `file` that are not on the machine yet. An app
    /// taken over from another system keeps the exact images it ran with.
    pub(super) async fn pull_missing(&self, job: &JobHandle, file: &ComposeFile) -> Result<(), DomainError> {
        let mut images: Vec<ImageRef> = Vec::new();
        for (_, image) in file.images() {
            if !images.contains(&image) && !self.images.exists(&image).await? {
                images.push(image);
            }
        }
        self.pull(job, images).await
    }

    async fn pull(&self, job: &JobHandle, images: Vec<ImageRef>) -> Result<(), DomainError> {
        let steps = images.len();
        for (step, image) in images.iter().enumerate() {
            job.phase(JobPhase::Pulling, format!("downloading {image}"));
            self.images
                .pull(image, &|bytes| job.pull_progress(step, steps, bytes))
                .await?;
        }
        Ok(())
    }

    /// Keeps `base` as the app's original file (and as the file the user
    /// accepted), then brings the app up with its saved settings applied.
    pub(super) async fn start(&self, job: &JobHandle, base: &ComposeFile) -> Result<(), DomainError> {
        let id = job.app();
        let settings = self.settings.get(id).await?;
        super::consent::keep_base(self, id, base).await?;
        self.launch(job, base, &settings).await
    }

    /// Writes `base` with `settings` applied as the file the app runs from and
    /// brings the app up, creating the shared network first when it is used.
    pub(super) async fn launch(
        &self,
        job: &JobHandle,
        base: &ComposeFile,
        settings: &AppSettings,
    ) -> Result<(), DomainError> {
        let id = job.app();
        if settings.network == AppNetwork::Shared {
            self.networks.ensure_network(SHARED_NETWORK).await?;
        }
        let gpu = match settings.gpu {
            GpuMode::Auto => self.gpu.detect().await?,
            GpuMode::None => GpuDevices::default(),
        };
        let path = self
            .files
            .write_compose(id, &base.with_settings(settings, &gpu).to_yaml()?)
            .await?;
        job.phase(JobPhase::Starting, "starting containers");
        self.compose.up(&id.project(), &path).await
    }

    /// Undoes a failed install: containers, compose files and, when the install
    /// created it, the data folder. Errors here are logged, not returned.
    pub(super) async fn clean_failed_install(&self, id: &AppId, created_data: bool) {
        tracing::info!(app = %id, delete_data = created_data, "removing a failed install");
        let path = self.files.compose_path(id);
        let steps = [
            self.compose.down(&id.project(), Some(&path), false).await,
            self.files.remove_app(id).await,
            if created_data {
                self.files.remove_data(id).await
            } else {
                Ok(())
            },
        ];
        for e in steps.into_iter().filter_map(Result::err) {
            tracing::warn!(app = %id, error = %e, "cleanup after a failed install");
        }
    }
}
