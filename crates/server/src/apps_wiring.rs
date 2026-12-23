//! Composition of the apps feature: its use cases, and the two background
//! loops it needs (the daily update check and Docker's container events).

use lar_application::app_access::GetAppAccess;
use lar_domain::files::Trash;
use lar_infrastructure::app_access::SqliteAppAccessStore;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use lar_api::apps::{AppJobsState, AppsState};
use lar_application::apps::{
    AppsRuntime, AutoUpdateApps, CheckAppCompose, CheckAppFraming, CheckUpdates, ControlApp,
    ConvertCustomApp, DownloadAppLogs, EditAppCompose, FollowJobLog, GetAppCompose, GetAppLogs,
    GetAppSettings, GetAppStats, GetAppVersions, GetGpu, GetJobLog, InstallCustomApp, InstallStoreApp,
    JobBoard, ListApps, ListAppsUsage, ListJobs, ListPresence, OpenAppFrame, PlanInstall, RemoveApp,
    RepairAppPermissions, ResetAppCompose, RollbackApp, UpdateApp, UpdateAppSettings, WatchAppEvents,
};
use lar_domain::apps::{FrameListeners, InstallDefaults};
use lar_domain::store::CatalogCache;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::apps::{
    BollardEngine, BroadcastAppEvents, BroadcastJobLogs, DockerComposeCli, HostGpuProbe, HttpPageProbe,
    LarComposeSources, LocalAppFiles, ProcHostPorts, SqliteAppRepository, SqliteAppSettings, TokioTaskRunner,
    docker_arch, host_timezone,
};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::config::Config;

/// The apps feature, ready for the router, and its background loops.
pub struct Apps {
    pub state: AppsState,
    pub jobs: AppJobsState,
    pub background: Vec<JoinHandle<()>>,
    /// The ports the apps jobs share, for features that read the apps records.
    pub runtime: AppsRuntime,
    pub backup_activity: Arc<lar_application::backups::Activity>,
}

/// Builds the apps feature. Jobs and loops stop when `shutdown` fires.
pub fn build(
    config: &Config,
    db: SqlitePool,
    catalog: Arc<dyn CatalogCache>,
    trash: Arc<dyn Trash>,
    frames: Arc<dyn FrameListeners>,
    notifier: Option<Arc<dyn lar_domain::notifications::Notifier>>,
    shutdown: &CancellationToken,
) -> anyhow::Result<Apps> {
    let repo = Arc::new(SqliteAppRepository::new(db.clone()));
    let access = GetAppAccess::new(Arc::new(SqliteAppAccessStore::new(db.clone())));
    let engine = Arc::new(BollardEngine::connect());
    let events = Arc::new(BroadcastAppEvents::default());
    let files_root = std::fs::canonicalize(&config.files_root)
        .with_context(|| format!("resolve {}", config.files_root.display()))?;
    let rt = AppsRuntime {
        protection: Default::default(),
        repo: repo.clone(),
        settings: Arc::new(SqliteAppSettings::new(db)),
        networks: engine.clone(),
        gpu: Arc::new(HostGpuProbe::new("/dev", engine.as_ref().clone())),
        engine: engine.clone(),
        images: engine.clone(),
        compose: Arc::new(DockerComposeCli::default()),
        files: Arc::new(LocalAppFiles::new(&config.data_dir.join("apps"), &files_root)?.with_trash(trash)),
        host_ports: Arc::new(ProcHostPorts::default()),
        tasks: Arc::new(TokioTaskRunner::new(shutdown.child_token())),
        secrets: Arc::new(lar_infrastructure::apps::OsSecretSource),
        catalog,
        notifier,
        board: JobBoard::new(events.clone(), Arc::new(BroadcastJobLogs::default())),
        defaults: Arc::new(InstallDefaults {
            arch: docker_arch().to_owned(),
            puid: config.apps_puid,
            pgid: config.apps_pgid,
            tz: host_timezone(),
            files_root: files_root.to_string_lossy().into_owned(),
        }),
    };
    let updates = Arc::new(CheckUpdates::new(rt.clone()));
    let watch = WatchAppEvents::new(events, engine.clone());
    let list = ListApps::new(
        repo.clone(),
        engine.clone(),
        rt.settings.clone(),
        rt.board.clone(),
    );
    let background = vec![
        tokio::spawn(check_updates_daily(
            AutoUpdateApps::new(rt.clone(), updates.clone(), UpdateApp::new(rt.clone())),
            shutdown.child_token(),
        )),
        tokio::spawn(forward_docker_events(watch.clone(), shutdown.child_token())),
    ];
    let backup_activity = Arc::new(lar_application::backups::Activity::default());
    Ok(Apps {
        state: AppsState {
            public_hosts: None,
            list: list.clone(),
            control: ControlApp::new(repo.clone(), engine.clone()).with_storage(&rt),
            logs: GetAppLogs::new(repo.clone(), engine.clone()),
            download_logs: DownloadAppLogs::new(repo.clone(), engine.clone()),
            stats: GetAppStats::new(repo.clone(), engine.clone()),
            usage: ListAppsUsage::new(repo.clone(), engine),
            framing: CheckAppFraming::new(repo.clone(), Arc::new(HttpPageProbe::new()?)),
            frame: OpenAppFrame::new(repo, frames),
            access,
        },
        jobs: AppJobsState {
            plan: PlanInstall::new(rt.clone()),
            install: InstallStoreApp::new(rt.clone()),
            custom: InstallCustomApp::new(rt.clone()),
            convert: ConvertCustomApp::new(rt.clone(), Arc::new(LarComposeSources)),
            update: UpdateApp::new(rt.clone()),
            rollback: RollbackApp::new(rt.clone()),
            remove: RemoveApp::new(rt.clone()),
            move_data: lar_application::apps::MoveAppData::new(rt.clone(), backup_activity.clone()),
            repair_permissions: RepairAppPermissions::new(rt.clone()),
            settings: GetAppSettings::new(rt.clone()),
            update_settings: UpdateAppSettings::new(rt.clone()),
            compose: GetAppCompose::new(rt.clone()),
            check_compose: CheckAppCompose::new(rt.clone()),
            edit_compose: EditAppCompose::new(rt.clone()),
            reset_compose: ResetAppCompose::new(rt.clone()),
            gpu: GetGpu::new(rt.gpu.clone()),
            jobs: ListJobs::new(rt.board.clone()),
            job_log: GetJobLog::new(rt.board.clone()),
            follow_log: FollowJobLog::new(rt.board.clone()),
            presence: ListPresence::new(list, rt.board.clone()),
            versions: GetAppVersions::new(rt.clone(), updates.clone()),
            updates,
            events: watch,
        },
        background,
        backup_activity,
        runtime: rt,
    })
}

/// Looks for app updates a few minutes after start (the catalog is fresh by
/// then) and once a day after that, installing the ones set to update themselves.
async fn check_updates_daily(round: AutoUpdateApps, shutdown: CancellationToken) {
    const FIRST: Duration = Duration::from_secs(5 * 60);
    const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);
    let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + FIRST, PERIOD);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = shutdown.cancelled() => return,
            _ = ticks.tick() => {}
        }
        tokio::select! {
            () = shutdown.cancelled() => return,
            result = round.execute() => match result {
                Ok(r) => tracing::info!(
                    found = r.found.len(),
                    started = r.started.len(),
                    held = r.held.len(),
                    "app update check done"
                ),
                Err(e) => tracing::warn!(error = %e, "app update check failed"),
            },
        }
    }
}

/// Feeds Docker's container events into the app event stream, reconnecting
/// with a growing pause (5 s up to 5 min) while Docker is away.
async fn forward_docker_events(watch: WatchAppEvents, shutdown: CancellationToken) {
    const FIRST_PAUSE: Duration = Duration::from_secs(5);
    const MAX_PAUSE: Duration = Duration::from_secs(5 * 60);
    let mut pause = FIRST_PAUSE;
    loop {
        let wait = tokio::select! {
            () = shutdown.cancelled() => return,
            result = watch.forward_docker_events() => match result {
                Ok(()) => {
                    pause = FIRST_PAUSE;
                    FIRST_PAUSE
                }
                Err(e) => {
                    tracing::debug!(error = %e, "docker events unavailable");
                    let wait = pause;
                    pause = (pause * 2).min(MAX_PAUSE);
                    wait
                }
            },
        };
        tokio::select! {
            () = shutdown.cancelled() => return,
            () = tokio::time::sleep(wait) => {}
        }
    }
}
