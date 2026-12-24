//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

mod account_wiring;
mod api_tokens_wiring;
mod approvals_wiring;
mod apps_wiring;
mod automations_wiring;
mod backup_check;
mod backups_schedule;
mod backups_wiring;
mod cli;
mod cloud_drives_wiring;
mod cloudflare_oauth_wiring;
mod config;
mod connection_ends;
mod ddns_wiring;
mod disks_monitor;
mod docker_space_wiring;
mod energy_sampler;
mod exposure_listeners;
mod factory_reset_wiring;
mod file_index_wiring;
mod file_index_worker;
mod files_wiring;
mod frame_listeners;
mod history_recorder;
mod https;
mod imports_worker;
mod migrate;
mod migration_installer;
mod network_watch;
mod notifications_wiring;
mod passkeys_wiring;
mod power_schedule;
mod recover_settings;
mod remote_mounts_boot;
mod settings_transfer_wiring;
mod shares_wiring;
mod store_wiring;
mod two_factor_wiring;
mod updates_wiring;
mod ups_wiring;
mod vms_wiring;
mod wireguard_wiring;

use lar_api::shared_folders::SharedFoldersState;
use lar_application::app_access::{GetAppAccess, SetAppAccess};
use lar_application::shared_folders::{ListFolderGrants, SetFolderGrants};
use lar_infrastructure::app_access::SqliteAppAccessStore;
use lar_infrastructure::shared_folders::SqliteFolderGrantStore;
use std::future::IntoFuture;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use lar_api::AppState;
use lar_api::auth::AuthState;
use lar_api::certificates::CertificatesState;
use lar_api::cloudflare::CloudflareState;
use lar_api::desktop::DesktopState;
use lar_api::disks::DisksState;
use lar_api::gateway::{GatewayState, TunnelGateway, Upstreams};
use lar_api::imports::ImportsState;
use lar_api::links::LinksState;
use lar_api::media::MediaState;
use lar_api::migration::MigrationState;
use lar_api::network::{DnsState, NetworkState};
use lar_api::power::PowerState;
use lar_api::remote_mounts::RemoteMountsState;
use lar_api::settings::SettingsState;
use lar_api::share_links::ShareLinksState;
use lar_api::shares::SharesState;
use lar_api::ssh::SshState;
use lar_api::system::SystemState;
use lar_api::tailscale::TailscaleState;
use lar_api::terminal::TerminalState;
use lar_api::volumes::VolumesState;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::certificates::{
    ActivateStoredCertificates, AnswerHttpChallenge, ConfigureAcme, DisableLocalHttps, EnableLocalHttps,
    GetAcmeSettings, GetLocalCa, Http01Tokens, IssueAcmeCertificate, ListCertificates, LocalIssuer,
    RenewAcmeCertificate, RenewLocalCertificate, SetCloudflareToken,
};
use lar_application::cloudflare::{
    AppAddressTunnel, CleanupAppPublicNames, ConnectTunnel, DisableAppAddresses, EditAppAddress,
    EnableAppAddresses, ForgetCloudflare, GetAppAddressSetup, GetAppAddresses, GetTunnel, ListAppPublicHosts,
    ListPublications, PreviewAppAddressLabel, PreviewAppAddresses, PublicationResources, Publish,
    RemoveTunnel, ResolveTunnelHost, RestoreTunnel, SetAutoNewApps, SetTunnel, TunnelLock, Unpublish,
};
use lar_application::desktop::{GetDesktopLayout, SaveDesktopLayout};
use lar_application::disks::{
    DismissDiskAlert, GetDiskHealth, ListDiskAlerts, ListDisks, MountLock, MountPartition, RefreshDiskHealth,
    UnmountPartition,
};
use lar_application::gateway::{
    CreateRoute, DeleteRoute, ListRoutes, ProxyTrust, PruneOrphanRoutes, ResolveRoute, UpdateRoute,
};
use lar_application::imports::{
    CancelImport, ImportCancels, ImportDeps, ListImports, RunImport, SubmitImport, WatchImport,
};
use lar_application::links::{AddLink, LinkIconImage, ListLinks, RemoveLink, UpdateLink};
use lar_application::media::{GetAcceleration, GetVideoInfo, StreamVideo};
use lar_application::migration::{LarSide, PreviewMigration};
use lar_application::network::{
    ChangeCoordinator, ConfirmChange, ConnectWifi, DisconnectWifi, ForgetWifi, GetDns, GetNetworkStatus,
    ListWifiNetworks, ReapplyPrimaryLink, ScanWifi, SetDns, SetPrimaryLink, SetWifiEnabled,
};
use lar_application::power::{
    AddWolDevice, EnergyLedger, GetEnergySettings, GetEnergyUsage, GetPowerNow, GetPowerSchedule,
    ListWolDevices, PowerActionGate, RecordEnergySample, RemoveWolDevice, RequestPowerAction,
    UpdateEnergySettings, UpdatePowerSchedule, WakeWolDevice,
};
use lar_application::remote_mounts::{
    AutoMountRemotes, CreateRemoteMount, DeleteRemoteMount, DiscoverShares, ListRemoteMounts, MountRemote,
    RemoteMountDeps, UnmountRemote, UpdateRemoteMount,
};
use lar_application::settings::{GetSettings, GetWallpaper, UpdateSettings, UploadWallpaper};
use lar_application::share_links::{
    CreateShareLink, DeleteShareLink, DownloadShared, ListShareLinks, ListSharedFolder, OpenShare,
    ShareAccess, UnlockShare,
};
use lar_application::shares::{
    CreateShare, DeleteShare, GetTimeMachine, ListShares, SetSmbPassword, SetTimeMachine, SetUpSamba,
    SyncShares, UpdateShare,
};
use lar_application::ssh::{GetSshAccess, UpdateSshAccess};
use lar_application::system::{
    GetHistory, GetServerAddresses, GetSystemMetrics, GetSystemSummary, ListProcesses, ReadJournal,
    RecordHistory, RestartServer,
};
use lar_application::tailscale::{
    ConnectTailscale, CreateExposure, DeleteExposure, DisconnectTailscale, ExposureLock, ForgetTailscaleKey,
    GetTailscaleSettings, GetTailscaleStatus, InstallTailscale, ListExposures, LogoutTailscale,
    RefreshTailscaleCertificate, RestoreExposures, ResumeTailscale, StartTailscaleService,
};
use lar_application::terminal::OpenTerminal;
use lar_application::volumes::ListVolumes;
use lar_domain::imports::ImportJobStore as _;
use lar_infrastructure::auth::{
    Argon2PasswordHasher, OsTokenSource, SqliteSessionStore, SqliteUserRepository, SystemClock,
};
use lar_infrastructure::certificates::{
    CloudflareDns, InstantAcmeClient, RcgenAuthority, RustlsCertificates, SqliteAcmeSettings,
    SqliteCertificateStore, SystemNetworkIdentity,
};
use lar_infrastructure::cloudflare::{
    CloudflareTunnelAdmin, CloudflareTunnelApi, DockerConnector, SqliteAppAddressNames,
    SqliteAppAddressStore, SqlitePublicationStore, SqliteTunnelStore,
};
use lar_infrastructure::desktop::SqliteDesktopLayoutStore;
use lar_infrastructure::disks::{
    LsblkProbe, SmartctlReader, SqliteAlertStore, SystemMounter, WatchHealthCache,
};
use lar_infrastructure::files::{LocalFileStore, LocalTrash, LocalUploadSessions, SqliteSidebarStore};
use lar_infrastructure::gateway::{SqliteGateSessionStore, SqliteRouteRepository};
use lar_infrastructure::imports::{
    ChannelImportQueue, LocalImportFiles, SqliteImportJobStore, WatchProgressHub,
};
use lar_infrastructure::links::{HttpIconFetcher, SqliteLinkStore};
use lar_infrastructure::media::FfmpegTranscoder;
use lar_infrastructure::migration::{DockerLegacyStacks, HomeioSource};
use lar_infrastructure::network::{
    NetworkManagerCheckpoints, NetworkManagerControl, NetworkManagerDns, NmBus, SqlitePrimaryLinkStore,
    UdpDnsProbe,
};
use lar_infrastructure::power::{
    DateOffset, PmicMeter, SqliteEnergySettingsStore, SqliteEnergyStore, SqlitePowerScheduleStore,
    SqliteWolDeviceStore, SystemctlPower, UdpWakeSender, probe_power_meter,
};
use lar_infrastructure::remote_mounts::{
    CommandShareBrowser, CredentialsDir, ProcMountTable, SqliteRemoteMountRepository, SystemNetworkMounter,
};
use lar_infrastructure::settings::{HostTimezone, LocalWallpaperStore, SqliteSettingsStore};
use lar_infrastructure::share_links::{LocalShareContent, SqliteShareLinkRepository};
use lar_infrastructure::shares::{SmbpasswdUsers, SqliteShareStore};
use lar_infrastructure::ssh::SystemSsh;
use lar_infrastructure::system::{
    InterfaceAddressProbe, JournalctlJournal, ProcfsMetricsProbe, ProcfsProcessProbe, ProcfsSelfUsage,
    ProcfsSystemProbe, SqliteHistoryStore,
};
use lar_infrastructure::tailscale::{SqliteExposureStore, SqliteTailscaleSettingsStore, TailscaleCli};
use lar_infrastructure::terminal::PtyShellSpawner;
use lar_infrastructure::volumes::StatvfsSpaceProbe;
use tokio_util::sync::CancellationToken;
use tower_http::services::{ServeDir, ServeFile};
use tracing_subscriber::EnvFilter;

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let command = match cli::parse(&args) {
        Ok(cli::Command::Version) => {
            println!("lar {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Ok(cli::Command::Help) => {
            println!("{}", cli::USAGE);
            return Ok(());
        }
        Ok(command) => command,
        Err(error) => {
            eprintln!("lar: {error}\nTry 'lar --help' for usage.");
            std::process::exit(2);
        }
    };
    run(command)
}

#[tokio::main]
async fn run(command: cli::Command<'_>) -> anyhow::Result<()> {
    use std::io::IsTerminal;

    let tracing = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()));
    let tracing = if std::io::stdout().is_terminal() {
        tracing
    } else {
        tracing.with_ansi(false)
    };
    if std::env::var_os("JOURNAL_STREAM").is_some() {
        tracing.without_time().init();
    } else {
        tracing.init();
    }
    if let cli::Command::RecoverSettings { prepared } = command {
        return recover_settings::apply(prepared).await;
    }
    let config = config::Config::from_env()?;
    if config.trial {
        tracing::info!("trial mode: network, power, Samba and time-zone changes are refused");
    }

    std::fs::create_dir_all(&config.data_dir)
        .with_context(|| format!("create {}", config.data_dir.display()))?;
    let _instance = recover_settings::lock_data_dir(&config.data_dir)?;
    factory_reset_wiring::apply_at_boot(&config)?;
    let db = lar_infrastructure::db::open(&config.data_dir.join("lar.db")).await?;

    if let cli::Command::Migrate { backup } = command {
        return migrate::run(backup, &config, db).await;
    }

    lar_infrastructure::staging::recover(config.data_dir.join("staging"))?;
    let store = Arc::new(LocalFileStore::open(&config.files_root)?);
    let share_content = Arc::new(LocalShareContent::new(LocalFileStore::clone(&store)));
    let trash = Arc::new(LocalTrash::open(
        &config.files_root,
        config.data_dir.join("trash"),
        db.clone(),
    )?);
    let transcoder = Arc::new(FfmpegTranscoder::open(&config.files_root)?);
    let media = MediaState {
        acceleration: GetAcceleration::new(transcoder.clone()),
        video_info: GetVideoInfo::new(transcoder.clone()),
        stream_video: StreamVideo::new(transcoder),
    };
    let file_index = file_index_wiring::build(db.clone(), &config.files_root)?;
    let files_shared = files_wiring::Shared {
        files_root: config.files_root.clone(),
        apps_dir: config.data_dir.join("apps"),
        db: db.clone(),
        trash: trash.clone(),
        uploads: Arc::new(
            LocalUploadSessions::open(&config.data_dir.join("uploads"))?.on_disks_of(&config.files_root)?,
        ),
        thumbnails: config.data_dir.join("thumbnails"),
        index_status: file_index.status,
        set_index: file_index.set,
    };
    let mut files = files_wiring::files_state(
        &config.files_root,
        Arc::new(SqliteSidebarStore::new(db.clone())),
        trash.clone(),
        &files_shared,
        Some(file_index.search),
    )?;
    let folder_grants = Arc::new(SqliteFolderGrantStore::new(db.clone()));
    let shared_folders = SharedFoldersState {
        list: ListFolderGrants::new(folder_grants.clone()),
        set: SetFolderGrants::new(folder_grants),
    };
    files.homes = Some(Arc::new(files_wiring::MemberHomes::new(
        config.files_root.clone(),
        files_shared,
        shared_folders.list.clone(),
    )));
    let nm = NmBus::default();
    let network_control = Arc::new(NetworkManagerControl::new(nm.clone()));
    let network_changes = ChangeCoordinator::new(
        Arc::new(NetworkManagerCheckpoints::new(nm.clone())),
        Arc::new(SqlitePrimaryLinkStore::new(db.clone())),
        Arc::new(SystemClock),
        Arc::new(OsTokenSource),
    );
    let network = NetworkState {
        status: GetNetworkStatus::new(network_control.clone(), network_changes.clone()),
        scan: ScanWifi::new(network_control.clone()),
        list_networks: ListWifiNetworks::new(network_control.clone()),
        connect: ConnectWifi::new(network_control.clone(), network_changes.clone()),
        disconnect: DisconnectWifi::new(network_control.clone(), network_changes.clone()),
        forget: ForgetWifi::new(network_control.clone(), network_changes.clone()),
        set_wifi_enabled: SetWifiEnabled::new(network_control.clone(), network_changes.clone()),
        set_primary: SetPrimaryLink::new(network_control.clone(), network_changes.clone()),
        confirm: ConfirmChange::new(network_changes.clone()),
    };
    let dns_settings = Arc::new(NetworkManagerDns::new(nm.clone()));
    let dns = DnsState {
        get: GetDns::new(dns_settings.clone()),
        set: SetDns::new(dns_settings, Arc::new(UdpDnsProbe::default())),
    };
    let shutdown = CancellationToken::new();
    let (store, catalog) = store_wiring::build(&config.data_dir, db.clone(), &config.store_url)?;
    // Certificates the HTTPS listeners serve; filled in by the certificates feature below.
    let serving = Arc::new(RustlsCertificates::default());
    let frames = Arc::new(frame_listeners::LanFrameListeners::new(
        config.addr.ip(),
        config
            .https_addr
            .map(|_| serving.clone().server_config())
            .transpose()?,
        lar_api::gateway::LarOrigin {
            http_port: config.addr.port(),
            https_port: config.https_addr.map(|a| a.port()),
        },
        shutdown.clone(),
    ));
    let settings_store = Arc::new(SqliteSettingsStore::new(db.clone()));
    let (notifications, notifier) = notifications_wiring::build(db.clone(), settings_store.clone())?;
    let mut apps = apps_wiring::build(
        &config,
        db.clone(),
        catalog,
        trash,
        frames,
        Some(notifier.clone()),
        &shutdown,
    )?;
    let (docker_space, docker_space_weekly) =
        docker_space_wiring::build(&apps.runtime, db.clone(), config.trial, shutdown.child_token());
    tokio::spawn(network_watch::keep_primary_link(
        ReapplyPrimaryLink::new(network_control, network_changes),
        nm,
        shutdown.clone(),
    ));

    // The disks holding these are never mounted or unmounted from the UI.
    let files_root = std::fs::canonicalize(&config.files_root)
        .with_context(|| format!("resolve {}", config.files_root.display()))?;
    let protected = vec![
        "/".into(),
        std::fs::canonicalize(&config.data_dir)
            .with_context(|| format!("resolve {}", config.data_dir.display()))?,
        files_root.clone(),
    ];
    let volumes = files_root.join("Volumes");
    let disk_probe = Arc::new(LsblkProbe);
    let smart = Arc::new(SmartctlReader::default());
    let disk_alerts = Arc::new(SqliteAlertStore::new(db.clone()));
    let disk_health = Arc::new(WatchHealthCache::default());
    let mounter = Arc::new(SystemMounter::new(volumes.clone()));
    let mount_lock = MountLock::default();
    let disks = DisksState {
        list: ListDisks::new(disk_probe.clone(), disk_health.clone(), protected.clone()),
        health: GetDiskHealth::new(disk_probe.clone(), smart.clone()),
        mount: MountPartition::new(
            disk_probe.clone(),
            mounter.clone(),
            mount_lock.clone(),
            protected.clone(),
        ),
        unmount: UnmountPartition::new(
            disk_probe.clone(),
            mounter,
            mount_lock,
            volumes.clone(),
            protected,
        ),
        list_alerts: ListDiskAlerts::new(disk_alerts.clone()),
        dismiss_alert: DismissDiskAlert::new(disk_alerts.clone()),
    };
    let refresh_disks =
        RefreshDiskHealth::new(disk_probe, smart, disk_alerts, disk_health, Arc::new(SystemClock));
    // Usage history: its own metrics probe so each point averages a whole minute.
    let history_store = Arc::new(SqliteHistoryStore::new(db.clone()));
    let record_history = RecordHistory::new(
        Arc::new(ProcfsMetricsProbe::default()),
        Arc::new(ProcfsSelfUsage::default()),
        history_store.clone(),
        Arc::new(SystemClock),
    );

    // Remote SMB/NFS shares share the volumes folder with USB disks. The data
    // directory holds their saved passwords, so only root may enter it.
    restrict_to_owner(&config.data_dir)?;
    let mount_table = ProcMountTable::default();
    let remote_deps = RemoteMountDeps::new(
        Arc::new(SqliteRemoteMountRepository::new(db.clone())),
        Arc::new(SystemNetworkMounter::new(
            volumes.clone(),
            CredentialsDir::new(config.data_dir.join("remote-mounts")),
            mount_table.clone(),
        )),
        Arc::new(mount_table),
    );
    let remote_mounts = RemoteMountsState {
        list: ListRemoteMounts::new(remote_deps.clone()),
        create: CreateRemoteMount::new(remote_deps.clone()),
        update: UpdateRemoteMount::new(remote_deps.clone()),
        delete: DeleteRemoteMount::new(remote_deps.clone()),
        mount: MountRemote::new(remote_deps.clone()),
        unmount: UnmountRemote::new(remote_deps.clone()),
        discover: DiscoverShares::new(Arc::new(CommandShareBrowser)),
        tasks: tokio_util::task::TaskTracker::new(),
    };
    let remote_tasks = remote_mounts.tasks.clone();
    let auto_mount = AutoMountRemotes::new(remote_deps);
    // Cloud drives (rclone) mount under the same volumes folder; tokens live under the data directory.
    let cloud = cloud_drives_wiring::build(db.clone(), &config.data_dir, &volumes, &shutdown)?;
    let cloud_mounter = cloud.mounter.clone();
    let volumes_state = VolumesState {
        list: ListVolumes::new(
            Arc::new(LsblkProbe),
            Arc::new(SqliteRemoteMountRepository::new(db.clone())),
            Arc::new(ProcMountTable::default()),
            Arc::new(StatvfsSpaceProbe::default()),
            files_root.clone(),
            volumes.clone(),
        )
        .with_cloud_drives(cloud.repo.clone(), cloud.mounter.clone()),
    };

    // Imports: one worker, jobs queued in a bounded channel. Jobs left open by
    // a previous run (crash, restart) are marked failed first.
    let import_store = Arc::new(SqliteImportJobStore::new(db.clone()));
    import_store.fail_unfinished(std::time::SystemTime::now()).await?;
    let (import_queue, import_jobs) = ChannelImportQueue::new(imports_worker::QUEUE_CAPACITY);
    let import_deps = ImportDeps {
        store: import_store,
        files: Arc::new(LocalImportFiles::open(&config.files_root)?),
        hub: Arc::new(WatchProgressHub::default()),
        queue: Arc::new(import_queue),
        cancels: ImportCancels::default(),
        clock: Arc::new(SystemClock),
    };
    let imports = ImportsState {
        submit: SubmitImport::new(import_deps.clone()),
        list: ListImports::new(import_deps.clone()),
        cancel: CancelImport::new(import_deps.clone()),
        watch: WatchImport::new(import_deps.clone()),
    };

    let activity_store = Arc::new(lar_infrastructure::activity::SqliteActivityStore::new(db.clone()));
    let (automations, check_automations) = automations_wiring::build(
        db.clone(),
        &apps.state,
        notifier.clone(),
        &files_root,
        &config.data_dir,
    );
    let backups = backups_wiring::build(
        &config,
        db.clone(),
        &apps,
        Arc::new(SystemClock),
        notifier.clone(),
        shutdown.child_token(),
    )
    .await;
    let wallpapers = Arc::new(LocalWallpaperStore::new(config.data_dir.join("wallpaper")));
    let settings = SettingsState {
        get: GetSettings::new(settings_store.clone()),
        update: {
            let update = UpdateSettings::new(
                settings_store.clone(),
                wallpapers.clone(),
                Arc::new(HostTimezone::system()),
            );
            if config.trial {
                update.lock_timezone()
            } else {
                update
            }
        },
        upload_wallpaper: UploadWallpaper::new(wallpapers.clone(), settings_store.clone()),
        get_wallpaper: GetWallpaper::new(settings_store.clone(), wallpapers),
    };
    let (ddns, ddns_loop) = ddns_wiring::build(db.clone(), notifier.clone(), shutdown.child_token())?;
    let (updates, updates_loop) = updates_wiring::build(
        config.update_repo.as_ref(),
        &config.data_dir,
        &config.web_dir,
        settings_store,
        apps.backup_activity.clone(),
        shutdown.child_token(),
    )?;
    let power_offset = Arc::new(DateOffset::system());
    let power_clock = Arc::new(SystemClock);
    let power_schedules = Arc::new(SqlitePowerScheduleStore::new(db.clone()));
    let get_power_schedule =
        GetPowerSchedule::new(power_schedules.clone(), power_offset.clone(), power_clock.clone());
    // One gate for the HTTP actions and the schedule: never two restarts at once.
    let request_power =
        RequestPowerAction::new(Arc::new(SystemctlPower::system()), PowerActionGate::default());
    let (ups, ups_loop) = ups_wiring::build(
        db.clone(),
        notifier.clone(),
        request_power.clone(),
        config.trial,
        shutdown.child_token(),
    );
    let power_meter = probe_power_meter(
        PmicMeter::system(),
        Path::new("/sys/class/powercap"),
        Path::new("/proc"),
    )
    .await;
    let energy_settings = Arc::new(SqliteEnergySettingsStore::new(db.clone()));
    let energy_store = Arc::new(SqliteEnergyStore::new(db.clone()));
    let energy_ledger = EnergyLedger::default();
    let wol_devices = Arc::new(SqliteWolDeviceStore::new(db.clone()));
    let power = PowerState {
        request: request_power.clone(),
        action_delay: std::time::Duration::from_secs(1),
        get_schedule: get_power_schedule.clone(),
        update_schedule: UpdatePowerSchedule::new(power_schedules, get_power_schedule.clone()),
        list_devices: ListWolDevices::new(wol_devices.clone()),
        add_device: AddWolDevice::new(wol_devices.clone()),
        remove_device: RemoveWolDevice::new(wol_devices.clone()),
        wake_device: WakeWolDevice::new(wol_devices, Arc::new(UdpWakeSender::broadcast())),
        now: GetPowerNow::new(energy_ledger.clone()),
        energy: GetEnergyUsage::new(
            energy_store.clone(),
            energy_settings.clone(),
            power_offset,
            power_meter.clone(),
            power_clock.clone(),
            energy_ledger.clone(),
        ),
        get_energy_settings: GetEnergySettings::new(energy_settings.clone()),
        update_energy_settings: UpdateEnergySettings::new(energy_settings.clone()),
    };
    let record_energy = RecordEnergySample::new(
        power_meter,
        energy_settings,
        energy_store,
        power_clock.clone(),
        energy_ledger,
    );

    let users = Arc::new(SqliteUserRepository::new(db.clone()));
    let share_changes = shares_wiring::coordinator(&config, db.clone(), &files_root)?;
    let shares = SharesState {
        list: ListShares::new(share_changes.clone()),
        create: CreateShare::new(share_changes.clone(), users.clone()),
        update: UpdateShare::new(share_changes.clone(), users.clone()),
        delete: DeleteShare::new(share_changes.clone()),
        set_password: SetSmbPassword::new(share_changes.clone(), users.clone(), Arc::new(SmbpasswdUsers)),
        get_time_machine: GetTimeMachine::new(share_changes.clone()),
        set_time_machine: SetTimeMachine::new(share_changes.clone(), users.clone()),
        setup: SetUpSamba::new(share_changes.clone()),
    };
    // Rewrites Samba's include file from the database once at start (nothing without Samba)
    // and, outside trial mode, adds its include line to smb.conf when missing, so installs
    // and updates need no manual step. In trial mode the previous installation serves from the same smb.conf.
    // Cancelling midway is safe: both files are swapped in by a single rename.
    let sync_shares = if config.trial {
        SyncShares::new(share_changes)
    } else {
        SyncShares::new(share_changes).setting_up_samba()
    };
    let shares_sync_stop = shutdown.child_token();
    tokio::spawn(async move {
        tokio::select! {
            () = shares_sync_stop.cancelled() => {}
            result = sync_shares.execute() => {
                if let Err(e) = result {
                    tracing::warn!(error = %e, "could not sync Samba shares at start-up");
                }
            }
        }
    });
    let migration = MigrationState {
        preview_homeio: PreviewMigration::new(
            Arc::new(HomeioSource::new(&config.homeio_env)),
            LarSide {
                users: users.clone(),
                apps: Arc::new(lar_infrastructure::apps::SqliteAppRepository::new(db.clone())),
                shares: Arc::new(SqliteShareStore::new(db.clone())),
                files_root: files_root.to_string_lossy().into_owned(),
            },
            Arc::new(DockerLegacyStacks::connect()),
        ),
    };
    let routes = Arc::new(SqliteRouteRepository::new(db.clone()));
    let tailscale: Arc<TailscaleCli> = Arc::new(TailscaleCli::new(config.data_dir.join("tailscale"))?);
    let cert_dir = config.data_dir.join("certificates");
    let cert_store = Arc::new(SqliteCertificateStore::open(db.clone(), cert_dir.clone())?);
    let acme_settings = Arc::new(SqliteAcmeSettings::new(db.clone()));
    let cloudflare_sign_in = cloudflare_oauth_wiring::CloudflareSignIn::build(
        db.clone(),
        notifier.clone(),
        shutdown.child_token(),
    )?;
    let cloudflare_credential = cloudflare_sign_in.credentials.clone();
    let cloudflare = Arc::new(CloudflareDns::new()?);
    let http01 = Http01Tokens::default();
    let identity = Arc::new(SystemNetworkIdentity);
    let local_issuer = LocalIssuer::new(
        Arc::new(RcgenAuthority),
        cert_store.clone(),
        serving.clone(),
        identity.clone(),
        Arc::new(SystemClock),
    );
    for (id, e) in ActivateStoredCertificates::new(cert_store.clone(), serving.clone())
        .execute()
        .await?
    {
        tracing::warn!(%id, error = %e, "stored certificate not served");
    }
    let issue_acme = IssueAcmeCertificate::new(
        Arc::new(InstantAcmeClient::new(cert_dir)),
        acme_settings.clone(),
        cert_store.clone(),
        serving.clone(),
        cloudflare.clone(),
        http01.clone(),
        cloudflare_credential.clone(),
    );
    let renew_acme = RenewAcmeCertificate::new(
        issue_acme.clone(),
        acme_settings.clone(),
        cert_store.clone(),
        Arc::new(SystemClock),
    );
    let links = Arc::new(SqliteLinkStore::new(db.clone()));
    let desktop_layout = Arc::new(SqliteDesktopLayoutStore::new(db.clone()));
    let refresh_tailscale =
        RefreshTailscaleCertificate::new(tailscale.clone(), cert_store.clone(), serving.clone());
    let exposures = Arc::new(SqliteExposureStore::new(db.clone()));
    let tailscale_settings = Arc::new(SqliteTailscaleSettingsStore::new(db.clone()));
    // Shared by the SSH group and Tailscale (which refuses to turn off while SSH is tailnet-only).
    let ssh = Arc::new(SystemSsh::default());
    let db_for_tunnel = db.clone();
    let share_repo = Arc::new(SqliteShareLinkRepository::new(db.clone()));
    let sessions = Arc::new(SqliteSessionStore::new(db.clone()));
    let hasher = Arc::new(Argon2PasswordHasher);
    let clock = Arc::new(SystemClock);
    let tokens = Arc::new(OsTokenSource);
    let file_requests = lar_api::file_requests::FileRequestsState::new(
        Arc::new(lar_infrastructure::file_requests::SqliteFileRequests::new(
            db.clone(),
            &files_root,
        )),
        clock.clone(),
        tokens.clone(),
        notifier.clone(),
    );
    let (two_factor, second_factor) = two_factor_wiring::build(
        db.clone(),
        hasher.clone(),
        sessions.clone(),
        clock.clone(),
        tokens.clone(),
    );
    let api_tokens = api_tokens_wiring::build(db.clone(), tokens.clone(), clock.clone());
    let approvals = approvals_wiring::build(db.clone(), clock.clone(), notifier.clone());
    let wireguard = wireguard_wiring::build(db.clone());
    let passkeys = passkeys_wiring::build(db.clone(), sessions.clone(), clock.clone(), tokens.clone());
    let app_access_store = Arc::new(SqliteAppAccessStore::new(db.clone()));
    let app_access = GetAppAccess::new(app_access_store.clone());
    let usage = lar_application::app_access::HomeUsage::new(
        app_access_store.clone(),
        files.info.clone(),
        notifier.clone(),
    );
    let measurements = usage.clone();
    spawn_every("member space", HOUR, shutdown.clone(), move || {
        let job = measurements.clone();
        async move { job.scan().await }
    });
    let transfer_db = db.clone();
    let (account, users_state) = account_wiring::build(db, hasher.clone(), clock.clone());
    let authenticate = Authenticate::new(sessions.clone(), clock.clone());
    let login = Login::new(
        users.clone(),
        hasher.clone(),
        sessions.clone(),
        clock.clone(),
        tokens.clone(),
    )
    .with_second_factor(second_factor)
    .with_notifier(notifier.clone());

    // Cloudflare connector: its token decides whether the gateway trusts CF-Connecting-IP.
    let proxy_trust = ProxyTrust::default();
    let publication_store = Arc::new(SqlitePublicationStore::new(db_for_tunnel.clone()));
    let prune_routes = PruneOrphanRoutes::new(apps.runtime.repo.clone(), routes.clone());
    let app_address_store = Arc::new(SqliteAppAddressStore::new(db_for_tunnel.clone()));
    let app_address_names = Arc::new(SqliteAppAddressNames::new(db_for_tunnel.clone()));
    let tunnel_hosts = ResolveTunnelHost::new(app_address_names.clone(), config.addr.port());
    let gate_sessions = Arc::new(SqliteGateSessionStore::new(db_for_tunnel.clone()));
    let tunnel_store = Arc::new(SqliteTunnelStore::new(db_for_tunnel));
    let tunnel_api = Arc::new(CloudflareTunnelApi::new()?);
    let tunnel_admin = Arc::new(CloudflareTunnelAdmin::new()?);
    // cloudflared runs on the host network and hands every published name to the gateway.
    let tunnel_origin = format!("http://127.0.0.1:{}", config.addr.port());
    let connector = Arc::new(DockerConnector::connect());
    let tunnel_lock = TunnelLock::default();
    let publication_resources = PublicationResources::new(tunnel_api.clone(), publication_store.clone());
    let unpublish = Unpublish::new(
        publication_resources.clone(),
        cloudflare_credential.clone(),
        tunnel_store.clone(),
        routes.clone(),
        app_address_store.clone(),
        tunnel_origin.clone(),
        tunnel_lock.clone(),
    );
    apps.jobs.remove = apps
        .jobs
        .remove
        .with_public_names(Arc::new(CleanupAppPublicNames::new(unpublish.clone())));
    let app_address_tunnel = AppAddressTunnel::new(
        tunnel_api.clone(),
        cloudflare_credential.clone(),
        tunnel_store.clone(),
        identity.clone(),
        config.addr,
    );
    let set_tunnel = SetTunnel::new(
        tunnel_store.clone(),
        connector.clone(),
        proxy_trust.clone(),
        tunnel_lock.clone(),
    );
    let connect_tunnel = ConnectTunnel::new(
        cloudflare_credential.clone(),
        tunnel_store.clone(),
        tunnel_admin.clone(),
        Arc::new(InterfaceAddressProbe::default()),
        set_tunnel.clone(),
        config.addr.port(),
    );
    let restore_tunnel = RestoreTunnel::new(
        tunnel_store.clone(),
        connector.clone(),
        proxy_trust.clone(),
        tunnel_lock.clone(),
    );
    let (factory_reset, restart) = factory_reset_wiring::build(
        &config,
        users.clone(),
        hasher.clone(),
        &apps.runtime,
        ForgetCloudflare::new(
            tunnel_store.clone(),
            connector.clone(),
            proxy_trust.clone(),
            tunnel_lock.clone(),
            cloudflare_credential.clone(),
        ),
        &shutdown,
    );
    let settings_transfer =
        settings_transfer_wiring::build(transfer_db, &config.data_dir, Arc::new(restart.clone()));
    let edit_app_address = EditAppAddress::new(app_address_tunnel.clone(), app_address_names);
    let gateway_state = GatewayState {
        app_access: app_access.clone(),
        list: ListRoutes::new(routes.clone()),
        create: CreateRoute::new(routes.clone()),
        update: UpdateRoute::new(routes.clone()),
        delete: DeleteRoute::new(routes.clone()),
        resolve: ResolveRoute::new(routes.clone()),
        // Same limiter as the main sign-in: one budget per client address.
        login: login.clone(),
        finish_sign_in: Some(two_factor.finish.clone()),
        logout: Logout::new(sessions.clone()),
        authenticate: authenticate.clone(),
        upstreams: Upstreams::default(),
        trust: proxy_trust.clone(),
        tunnel: Some(TunnelGateway::new(
            tunnel_hosts.clone(),
            gate_sessions,
            clock.clone(),
            tokens.clone(),
        )),
    };
    // Loopback listeners Tailscale forwards published apps to; each serves one route.
    let exposure_listeners = Arc::new(exposure_listeners::LoopbackListeners::new(
        gateway_state.clone(),
        shutdown.clone(),
    ));
    let exposure_lock = ExposureLock::default();
    let restore_exposures = RestoreExposures::new(
        exposures.clone(),
        tailscale.clone(),
        exposure_listeners.clone(),
        routes.clone(),
        exposure_lock.clone(),
    );

    let state_store_refresh = store.refresh.clone();
    let share_access = ShareAccess::new(share_repo.clone(), clock.clone());
    let share_links = ShareLinksState {
        create: CreateShareLink::new(
            share_repo.clone(),
            share_content.clone(),
            hasher.clone(),
            tokens.clone(),
            clock.clone(),
        ),
        list: ListShareLinks::new(share_repo.clone(), clock.clone()),
        delete: DeleteShareLink::new(share_repo),
        open: OpenShare::new(share_access.clone(), share_content.clone()),
        unlock: UnlockShare::new(share_access.clone(), hasher.clone(), tokens.clone()),
        list_folder: ListSharedFolder::new(share_access.clone(), share_content.clone()),
        download: DownloadShared::new(share_access, share_content),
    };

    let state = AppState {
        auth: AuthState {
            status: GetAuthStatus::new(users.clone(), authenticate.clone()),
            setup: SetupAdmin::new(
                users.clone(),
                hasher.clone(),
                sessions.clone(),
                clock.clone(),
                tokens.clone(),
            ),
            login: login.clone(),
            logout: Logout::new(sessions.clone()),
            authenticate: authenticate.clone(),
        },
        account,
        api_tokens,
        approvals,
        two_factor,
        passkeys,
        users: users_state,
        shared_folders,
        app_access: lar_api::app_access::AppAccessState {
            get: app_access.clone(),
            usage,
            groups: lar_application::app_access::ManageGroups::new(app_access_store.clone()),
            set: SetAppAccess::new(app_access_store),
        },
        system: SystemState {
            get_summary: GetSystemSummary::new(Arc::new(ProcfsSystemProbe::default())),
            get_metrics: GetSystemMetrics::new(Arc::new(ProcfsMetricsProbe::default())),
            list_processes: ListProcesses::new(Arc::new(ProcfsProcessProbe::default())),
            get_history: GetHistory::new(history_store.clone(), Arc::new(SystemClock)),
            get_addresses: GetServerAddresses::new(
                Arc::new(InterfaceAddressProbe::default()),
                tailscale.clone(),
                Arc::new(SystemClock),
            ),
            read_journal: ReadJournal::new(Arc::new(JournalctlJournal::system())),
            restart_server: RestartServer::new(Arc::new(restart.clone())),
            restart_delay: std::time::Duration::from_secs(1),
            shutdown: shutdown.child_token(),
            trial: config.trial,
        },
        files,
        media,
        terminal: TerminalState {
            open: OpenTerminal::new(Arc::new(PtyShellSpawner::login_shell())),
        },
        store,
        apps: lar_api::apps::AppsState {
            public_hosts: Some(ListAppPublicHosts::new(tunnel_hosts.clone())),
            ..apps.state
        },
        app_jobs: apps.jobs,
        migration,
        network,
        dns,
        power,
        notifications,
        activity: lar_api::activity::ActivityState {
            list: lar_application::activity::ListActivity::new(activity_store.clone()),
            record: lar_application::activity::RecordChange::new(activity_store, Arc::new(SystemClock)),
        },
        automations,
        disks,
        remote_mounts,
        cloud_drives: cloud.state,
        settings,
        shares,
        ssh: {
            let ssh = ssh.clone();
            let tailnet = GetTailscaleStatus::new(tailscale.clone());
            SshState {
                get: GetSshAccess::new(ssh.clone(), tailnet.clone()),
                update: UpdateSshAccess::new(ssh, tailnet),
            }
        },
        share_links,
        file_requests,
        volumes: volumes_state,
        wireguard,
        vms: vms_wiring::build(&config, &shutdown)?,
        docker_space,
        backups,
        imports,
        gateway: gateway_state,
        cloudflare: CloudflareState {
            app_addresses: lar_api::cloudflare::AppAddressesState {
                setup: GetAppAddressSetup::new(app_address_tunnel.clone(), publication_store.clone()),
                preview: PreviewAppAddresses::new(tunnel_hosts.clone(), config.addr.port()),
                read: GetAppAddresses::new(app_address_tunnel.clone(), tunnel_hosts),
                preview_label: PreviewAppAddressLabel::new(edit_app_address.clone()),
                edit: edit_app_address,
                enable: EnableAppAddresses::new(
                    app_address_tunnel,
                    connector.clone(),
                    publication_store.clone(),
                    app_address_store.clone(),
                    routes.clone(),
                    tunnel_lock.clone(),
                ),
                set_auto_new_apps: SetAutoNewApps::new(app_address_store.clone(), tunnel_lock.clone()),
                disable: DisableAppAddresses::new(
                    tunnel_api.clone(),
                    cloudflare_credential.clone(),
                    tunnel_store.clone(),
                    app_address_store.clone(),
                    tunnel_lock.clone(),
                ),
                trial: config.trial,
            },
            get_tunnel: GetTunnel::new(
                tunnel_store.clone(),
                connector.clone(),
                cloudflare_credential.clone(),
                tunnel_api.clone(),
            ),
            oauth: cloudflare_sign_in.state(connect_tunnel.clone()),
            connect_tunnel,
            set_tunnel,
            remove_tunnel: RemoveTunnel::new(
                tunnel_store.clone(),
                connector,
                proxy_trust,
                tunnel_lock.clone(),
                cloudflare_credential.clone(),
                tunnel_admin,
                app_address_store,
                publication_resources,
            ),
            list_publications: ListPublications::new(publication_store.clone()),
            publish: Publish::new(
                tunnel_api,
                cloudflare_credential.clone(),
                tunnel_store,
                publication_store,
                routes.clone(),
                tunnel_origin,
                tunnel_lock,
            ),
            unpublish,
        },
        certificates: CertificatesState {
            list: ListCertificates::new(cert_store.clone()),
            enable_local: EnableLocalHttps::new(local_issuer.clone()),
            disable_local: DisableLocalHttps::new(local_issuer.clone()),
            local_ca: GetLocalCa::new(cert_store.clone(), identity),
            acme_settings: GetAcmeSettings::new(acme_settings.clone(), cloudflare_credential.clone()),
            configure_acme: ConfigureAcme::new(acme_settings, cloudflare_credential.clone()),
            issue_acme,
            set_cloudflare_token: SetCloudflareToken::new(cloudflare, cloudflare_credential),
            answer_challenge: AnswerHttpChallenge::new(http01),
        },
        links: LinksState {
            list: ListLinks::new(links.clone()),
            add: AddLink::new(links.clone()),
            update: UpdateLink::new(links.clone()),
            remove: RemoveLink::new(links.clone()),
            icon: LinkIconImage::new(links, Arc::new(HttpIconFetcher::new()?)),
        },
        desktop: DesktopState {
            get: GetDesktopLayout::new(desktop_layout.clone()),
            save: SaveDesktopLayout::new(desktop_layout),
        },
        ddns,
        tailscale: TailscaleState {
            status: GetTailscaleStatus::new(tailscale.clone()),
            install: InstallTailscale::new(tailscale.clone()),
            start_service: StartTailscaleService::new(tailscale.clone()),
            connect: ConnectTailscale::new(tailscale.clone(), tailscale_settings.clone()),
            disconnect: DisconnectTailscale::new(tailscale.clone(), ssh.clone()),
            resume: ResumeTailscale::new(tailscale.clone(), tailscale_settings.clone()),
            settings: GetTailscaleSettings::new(tailscale.clone(), tailscale_settings.clone(), ssh.clone()),
            forget_key: ForgetTailscaleKey::new(tailscale_settings),
            logout: LogoutTailscale::new(tailscale.clone(), ssh),
            list_exposures: ListExposures::new(exposures.clone(), tailscale.clone()),
            create_exposure: CreateExposure::new(
                exposures.clone(),
                tailscale.clone(),
                exposure_listeners.clone(),
                routes,
                exposure_lock.clone(),
            ),
            delete_exposure: DeleteExposure::new(exposures, tailscale, exposure_listeners, exposure_lock),
        },
        updates,
        ups,
        factory_reset,
        settings_transfer,
        weather: weather_state()?,
        trial: config.trial,
    };
    let gateway = state.gateway.clone();
    // In the background: recreating a missing connector downloads its image.
    tokio::spawn(async move {
        match restore_tunnel.execute().await {
            Ok(true) => tracing::info!("cloudflare connector recreated"),
            Ok(false) => {}
            Err(e) => tracing::warn!(error = %e, "cloudflare connector not restored"),
        }
    });
    if let Err(error) = prune_routes.execute().await {
        tracing::warn!(%error, "could not finish removing orphaned gateway routes");
    }
    match restore_exposures.execute().await {
        Ok(0) => {}
        Ok(n) => tracing::info!(count = n, "tailscale exposures served again"),
        // Startup goes on: the exposures stay stored and show as inactive.
        Err(e) => tracing::warn!(error = %e, "tailscale exposures not restored"),
    }
    let renew_local = RenewLocalCertificate::new(local_issuer);
    spawn_every("local certificate", HOUR, shutdown.clone(), move || {
        let job = renew_local.clone();
        async move { job.execute().await }
    });
    spawn_every("let's encrypt certificate", DAY, shutdown.clone(), move || {
        let job = renew_acme.clone();
        async move { job.execute().await }
    });
    // Cheap when nothing changed: Tailscale renews only near the end and the
    // status call is local. Hourly so a fresh sign-in gets HTTPS soon.
    spawn_every("tailscale certificate", HOUR, shutdown.clone(), move || {
        let job = refresh_tailscale.clone();
        async move { job.execute().await }
    });

    // Any path the API does not claim is the web UI; unknown paths get index.html (client routing).
    let web = ServeDir::new(&config.web_dir).fallback(ServeFile::new(config.web_dir.join("index.html")));
    let app = lar_api::router(state).fallback_service(web);
    // Outermost: requests for app host names never reach LarOS's own routes.
    let app = lar_api::gateway::front(app, gateway);

    let https = match config.https_addr {
        Some(addr) => Some(tokio::spawn(https::serve(
            https::bind(addr).await?,
            serving.server_config()?,
            app.clone(),
            shutdown.clone(),
        ))),
        None => None,
    };
    // Background tasks stop when `shutdown` fires, right after the shutdown signal.
    let catalog_refresh = store_wiring::spawn_daily_refresh(state_store_refresh, shutdown.child_token());
    let automations_loop = automations_wiring::spawn(check_automations, shutdown.child_token());
    let disk_monitor = disks_monitor::spawn(
        refresh_disks,
        notifier,
        disks_monitor::EVERY,
        shutdown.child_token(),
    );
    let sampler = energy_sampler::spawn(record_energy, energy_sampler::EVERY, shutdown.child_token());
    let history = history_recorder::spawn(record_history, history_recorder::EVERY, shutdown.child_token());
    let indexer = file_index_worker::spawn(
        file_index.worker,
        file_index_worker::EVERY,
        shutdown.child_token(),
    );
    // Trial mode never powers the host off; a saved schedule waits for normal mode.
    let schedule = if config.trial {
        tokio::spawn(async {})
    } else {
        power_schedule::spawn(
            get_power_schedule,
            request_power,
            power_clock,
            power_schedule::BOOT_GRACE,
            shutdown.child_token(),
        )
    };
    let import_worker = imports_worker::spawn(
        import_jobs,
        RunImport::new(import_deps.clone()),
        import_deps.cancels,
        shutdown.child_token(),
    );
    let remote_boot = remote_mounts_boot::spawn(
        auto_mount,
        remote_mounts_boot::RETRY_AFTER,
        shutdown.child_token(),
    );
    let cloud_boot = cloud_drives_wiring::spawn_auto_mount(
        cloud.auto_mount,
        cloud_drives_wiring::RETRY_AFTER,
        shutdown.child_token(),
    );

    let listener = tokio::net::TcpListener::bind(config.addr)
        .await
        .with_context(|| format!("bind {}", config.addr))?;
    tracing::info!(addr = %config.addr, "lar listening");
    // SIGTERM is what systemd sends on stop, reboot and poweroff (including the
    // power feature's own actions): both signals shut down gracefully, so the
    // energy hour in progress is flushed.
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .context("listen for SIGTERM")?;
    let stop = shutdown.clone();
    tokio::spawn(async move {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = sigterm.recv() => {}
        }
        stop.cancel();
    });
    // Peer addresses feed the sign-in rate limit; server addresses the Wi-Fi switch.
    let server = axum::serve(listener, connection_ends::make_service(app))
        .with_graceful_shutdown(shutdown.clone().cancelled_owned())
        .into_future();
    // Graceful shutdown waits for every connection, and event streams (app events, logs
    // that follow, terminals) stay open as long as a tab does: after the drain time the
    // rest are dropped, so a restart or `systemctl stop` never hangs on an open tab.
    tokio::select! {
        served = server => served?,
        () = async {
            shutdown.cancelled().await;
            tokio::time::sleep(DRAIN_TIMEOUT).await;
        } => tracing::warn!("connections still open after the drain time; closing them"),
    }
    // Stops the background tasks; re-applying the network is idempotent, so stopping it midway is safe.
    shutdown.cancel();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        let _ = tokio::join!(
            disk_monitor,
            automations_loop,
            sampler,
            history,
            indexer,
            schedule,
            catalog_refresh,
            import_worker,
            docker_space_weekly,
            updates_loop,
            ups_loop,
            ddns_loop
        );
        for task in apps.background {
            let _ = task.await;
        }
    })
    .await;
    // Mounts in progress (boot and user requests) finish within their own
    // timeouts: dropping one midway could leave credentials or a stray mount.
    let _ = remote_boot.await;
    remote_tasks.close();
    remote_tasks.wait().await;
    // rclone processes: each mount is detached lazily, then the process gets a grace period.
    let _ = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let _ = cloud_boot.await;
        cloud_mounter.stop_all().await;
    })
    .await;
    if let Some(https) = https {
        https.await??;
    }
    if restart.requested() {
        tracing::warn!("exiting so the service manager restarts LarOS");
        std::process::exit(lar_infrastructure::factory_reset::RESTART_EXIT_CODE);
    }
    Ok(())
}

/// How long open connections get to finish once LarOS is stopping.
const DRAIN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const HOUR: std::time::Duration = std::time::Duration::from_secs(3600);
const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// Runs `job` right away and then every `period` until shutdown. `job` answers
/// `true` when it renewed `what`; failures are logged and retried next round.
fn spawn_every<F, Fut>(what: &'static str, period: std::time::Duration, shutdown: CancellationToken, job: F)
where
    F: Fn() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<bool, lar_domain::DomainError>> + Send,
{
    tokio::spawn(async move {
        let mut every = tokio::time::interval(period);
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                _ = every.tick() => match job().await {
                    Ok(true) => tracing::info!(what, "renewed"),
                    Ok(false) => {}
                    Err(e) => tracing::warn!(what, error = %e, "renewal failed"),
                },
            }
        }
    });
}

/// Sets `dir` to mode 0700: it holds the database with saved share passwords.
fn restrict_to_owner(dir: &std::path::Path) -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .with_context(|| format!("restrict {}", dir.display()))
}

/// The weather widget's routes over Open-Meteo, with its forecast cache shared by both use cases.
fn weather_state() -> anyhow::Result<lar_api::weather::WeatherState> {
    let source: Arc<dyn lar_domain::weather::WeatherSource> =
        Arc::new(lar_infrastructure::weather::OpenMeteo::new()?);
    Ok(lar_api::weather::WeatherState {
        forecast: lar_application::weather::GetForecast::new(source.clone()),
        places: lar_application::weather::SearchPlaces::new(source),
    })
}
