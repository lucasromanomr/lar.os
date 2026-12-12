//! Everything the install, update and remove jobs share, and the steps they
//! have in common.

use std::collections::BTreeSet;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{
    AppFiles, AppId, AppLabel, AppNetwork, AppNetworks, AppRepository, AppSettings, AppSettingsRepository,
    ComposeFile, ComposeLine, ComposeRunner, ContainerEngine, GpuDevices, GpuMode, GpuProbe, HostPorts,
    ImageStore, InstallDefaults, InstalledApp, JobLogLevel, JobPhase, SHARED_NETWORK, SecretSource,
    TaskRunner,
};
use lar_domain::store::{CatalogCache, StoreApp};

use super::JobHandle;
use super::job_board::JobBoard;

/// The ports and settings app jobs work with, built once by the server.
#[derive(Clone)]
pub struct AppsRuntime {
    /// The backup service joins after the app ports are ready, before the server accepts requests.
    pub protection: Arc<std::sync::OnceLock<super::AppProtection>>,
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
    /// Random values for the secrets an install fills in.
    pub secrets: Arc<dyn SecretSource>,
    pub catalog: Arc<dyn CatalogCache>,
    pub notifier: Option<Arc<dyn lar_domain::notifications::Notifier>>,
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
        let report = self.notifier.clone().zip(self.board.get(job.id()));
        self.tasks.spawn(Box::pin(async move {
            let job = Arc::new(job);
            let outcome = work(rt, job.clone()).await;
            if let Err(e) = &outcome {
                tracing::warn!(app = %job.app(), error = %e, "app job failed");
            }
            match Arc::try_unwrap(job) {
                Ok(job) => {
                    let success = outcome.is_ok();
                    job.finish(outcome);
                    if let Some((notifier, snapshot)) = report {
                        notifier
                            .notify(super::job_notification::completed(&snapshot, success))
                            .await;
                    }
                }
                // The work kept a clone alive: the handle's drop marks the job failed.
                Err(_) => tracing::error!("app job handle still shared at the end"),
            }
        }));
    }

    /// Keeps `base` as the app's original file (and as the file the user
    /// accepted), then brings the app up with its saved settings applied.
    /// Installs, updates and rollbacks come this way, so they also repair
    /// the owners of the app's data folders.
    pub(super) async fn start(&self, job: &JobHandle, base: &ComposeFile) -> Result<(), DomainError> {
        let id = job.app();
        let settings = self.settings.get(id).await?;
        super::consent::keep_base(self, id, base).await?;
        self.bring_up(job, base, &settings, true).await
    }

    /// Writes `base` with `settings` applied as the file the app runs from and
    /// brings the app up, creating the shared network first when it is used.
    pub(super) async fn launch(
        &self,
        job: &JobHandle,
        base: &ComposeFile,
        settings: &AppSettings,
    ) -> Result<(), DomainError> {
        self.bring_up(job, base, settings, false).await
    }

    /// [`Self::launch`], creating the app's missing data folders first and,
    /// with `repair`, handing root-owned ones to the app's user.
    async fn bring_up(
        &self,
        job: &JobHandle,
        base: &ComposeFile,
        settings: &AppSettings,
        repair: bool,
    ) -> Result<(), DomainError> {
        let id = job.app();
        if settings.network == AppNetwork::Shared {
            self.networks.ensure_network(SHARED_NETWORK).await?;
        }
        let gpu = match settings.gpu {
            GpuMode::Auto => self.gpu.detect().await?,
            GpuMode::None => GpuDevices::default(),
        };
        for mount in &settings.overrides.volumes {
            if mount.container_path == lar_domain::apps::LIBRARY_TARGET {
                if !base.accepts_library(&mount.service) {
                    return Err(DomainError::conflict(
                        "app_library_changed",
                        "the service can no longer mount this library",
                    ));
                }
                // A disk may have disappeared or a link replaced the folder during a long pull.
                let relative = mount
                    .host_path
                    .strip_prefix(self.defaults.files_root.trim_end_matches('/'))
                    .and_then(|suffix| suffix.strip_prefix('/'))
                    .ok_or_else(lar_domain::apps::library_error)?;
                self.files
                    .verify_library(&lar_domain::files::RelativePath::parse(relative)?)
                    .await?;
            }
        }
        let mut file = base.with_settings(settings, &gpu);
        if id.as_str().starts_with("laros--") {
            file.check_recipe()?;
        }
        if let Some(target) = self.files.active_data(id).await? {
            file.relocate_data(&self.files.data_dir(id), &target)?;
        }
        let path = self.files.write_compose(id, &file.to_yaml()?).await?;
        self.prepare_data(job, &file, repair).await;
        job.phase(JobPhase::Starting, "starting containers");
        let output = |line: ComposeLine| job.log(compose_level(&line.text), line.text.trim());
        let up = self.compose.up(&id.project(), &path, &output).await;
        if up.is_err() {
            self.log_container_output(job).await;
        }
        up
    }

    /// The name and icon jobs show `app` with: the user's own when set.
    pub(super) async fn label_of(&self, app: &InstalledApp) -> Result<AppLabel, DomainError> {
        let settings = self.settings.get(&app.id).await?;
        Ok(AppLabel {
            name: settings.display_name.unwrap_or_else(|| app.name.clone()),
            icon: settings.icon_url.or_else(|| app.icon.clone()),
        })
    }

    /// Undoes a failed install: containers, compose files and, when the install
    /// created it, the data folder. Errors here are logged, not returned.
    pub(super) async fn clean_failed_install(&self, job: &JobHandle, created_data: bool) {
        let id = job.app();
        tracing::info!(app = %id, delete_data = created_data, "removing a failed install");
        job.log(JobLogLevel::Warn, "The install failed: removing what it created");
        let path = self.files.compose_path(id);
        let steps = [
            self.compose.down(&id.project(), Some(&path), false).await,
            self.files.remove_app(id).await,
            // Variables saved for the first start belong to an app that is not there.
            self.settings.delete(id).await,
            if created_data {
                self.files.remove_data(id).await
            } else {
                Ok(())
            },
        ];
        for e in steps.into_iter().filter_map(Result::err) {
            tracing::warn!(app = %id, error = %e, "cleanup after a failed install");
            job.log(JobLogLevel::Warn, &format!("Cleanup step failed: {e}"));
        }
    }
}

/// Compose prints progress and failures alike; a line that names an error is a warning.
fn compose_level(text: &str) -> JobLogLevel {
    if text.to_ascii_lowercase().contains("error") {
        JobLogLevel::Warn
    } else {
        JobLogLevel::Info
    }
}
