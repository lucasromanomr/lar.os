//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

mod config;
mod disks_monitor;
mod energy_sampler;
mod network_watch;
mod power_schedule;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use lar_api::AppState;
use lar_api::auth::AuthState;
use lar_api::disks::DisksState;
use lar_api::files::FilesState;
use lar_api::gateway::{GatewayState, Upstreams};
use lar_api::network::NetworkState;
use lar_api::power::PowerState;
use lar_api::settings::SettingsState;
use lar_api::system::SystemState;
use lar_api::terminal::TerminalState;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::disks::{
    DismissDiskAlert, GetDiskHealth, ListDiskAlerts, ListDisks, MountLock, MountPartition, RefreshDiskHealth,
    UnmountPartition,
};
use lar_application::files::{
    CreateDirectory, DeleteFromTrash, DownloadFile, ListDirectory, ListTrash, MoveEntry, RenameEntry,
    RestoreFromTrash, TrashEntry, UploadFile,
};
use lar_application::gateway::{CreateRoute, DeleteRoute, ListRoutes, ResolveRoute, UpdateRoute};
use lar_application::network::{
    ChangeCoordinator, ConfirmChange, ConnectWifi, DisconnectWifi, ForgetWifi, GetNetworkStatus,
    ListWifiNetworks, ReapplyPrimaryLink, ScanWifi, SetPrimaryLink, SetWifiEnabled,
};
use lar_application::power::{
    AddWolDevice, EnergyLedger, GetEnergySettings, GetEnergyUsage, GetPowerNow, GetPowerSchedule,
    ListWolDevices, PowerActionGate, RecordEnergySample, RemoveWolDevice, RequestPowerAction,
    UpdateEnergySettings, UpdatePowerSchedule, WakeWolDevice,
};
use lar_application::settings::{GetSettings, GetWallpaper, UpdateSettings, UploadWallpaper};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_application::terminal::OpenTerminal;
use lar_infrastructure::auth::{
    Argon2PasswordHasher, OsTokenSource, SqliteSessionStore, SqliteUserRepository, SystemClock,
};
use lar_infrastructure::disks::{
    LsblkProbe, SmartctlReader, SqliteAlertStore, SystemMounter, WatchHealthCache,
};
use lar_infrastructure::files::{LocalFileStore, LocalTrash};
use lar_infrastructure::gateway::SqliteRouteRepository;
use lar_infrastructure::network::{
    NetworkManagerCheckpoints, NetworkManagerControl, NmBus, SqlitePrimaryLinkStore,
};
use lar_infrastructure::power::{
    DateOffset, PmicMeter, SqliteEnergySettingsStore, SqliteEnergyStore, SqlitePowerScheduleStore,
    SqliteWolDeviceStore, SystemctlPower, UdpWakeSender, probe_power_meter,
};
use lar_infrastructure::settings::{HostTimezone, LocalWallpaperStore, SqliteSettingsStore};
use lar_infrastructure::system::{ProcfsMetricsProbe, ProcfsProcessProbe, ProcfsSystemProbe};
use lar_infrastructure::terminal::PtyShellSpawner;
use tokio_util::sync::CancellationToken;
use tower_http::services::{ServeDir, ServeFile};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let config = config::Config::from_env()?;

    std::fs::create_dir_all(&config.data_dir)
        .with_context(|| format!("create {}", config.data_dir.display()))?;
    let db = lar_infrastructure::db::open(&config.data_dir.join("lar.db")).await?;

    let store = Arc::new(LocalFileStore::open(&config.files_root)?);
    let trash = Arc::new(LocalTrash::open(
        &config.files_root,
        config.data_dir.join("trash"),
        db.clone(),
    )?);
    let files = FilesState {
        list: ListDirectory::new(store.clone()),
        download: DownloadFile::new(store.clone()),
        upload: UploadFile::new(store.clone()),
        create_dir: CreateDirectory::new(store.clone()),
        rename: RenameEntry::new(store.clone()),
        move_entry: MoveEntry::new(store),
        trash: TrashEntry::new(trash.clone()),
        list_trash: ListTrash::new(trash.clone()),
        restore: RestoreFromTrash::new(trash.clone()),
        delete_from_trash: DeleteFromTrash::new(trash),
    };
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
    let shutdown = CancellationToken::new();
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
        mount: MountPartition::new(disk_probe.clone(), mounter.clone(), mount_lock.clone(), protected),
        unmount: UnmountPartition::new(disk_probe.clone(), mounter, mount_lock, volumes),
        list_alerts: ListDiskAlerts::new(disk_alerts.clone()),
        dismiss_alert: DismissDiskAlert::new(disk_alerts.clone()),
    };
    let refresh_disks =
        RefreshDiskHealth::new(disk_probe, smart, disk_alerts, disk_health, Arc::new(SystemClock));

    let settings_store = Arc::new(SqliteSettingsStore::new(db.clone()));
    let wallpapers = Arc::new(LocalWallpaperStore::new(config.data_dir.join("wallpaper")));
    let settings = SettingsState {
        get: GetSettings::new(settings_store.clone()),
        update: UpdateSettings::new(
            settings_store.clone(),
            wallpapers.clone(),
            Arc::new(HostTimezone::system()),
        ),
        upload_wallpaper: UploadWallpaper::new(wallpapers.clone(), settings_store.clone()),
        get_wallpaper: GetWallpaper::new(settings_store, wallpapers),
    };
    let power_offset = Arc::new(DateOffset::system());
    let power_clock = Arc::new(SystemClock);
    let power_schedules = Arc::new(SqlitePowerScheduleStore::new(db.clone()));
    let get_power_schedule =
        GetPowerSchedule::new(power_schedules.clone(), power_offset.clone(), power_clock.clone());
    // One gate for the HTTP actions and the schedule: never two restarts at once.
    let request_power =
        RequestPowerAction::new(Arc::new(SystemctlPower::system()), PowerActionGate::default());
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
    let routes = Arc::new(SqliteRouteRepository::new(db.clone()));
    let sessions = Arc::new(SqliteSessionStore::new(db));
    let hasher = Arc::new(Argon2PasswordHasher);
    let clock = Arc::new(SystemClock);
    let tokens = Arc::new(OsTokenSource);
    let authenticate = Authenticate::new(sessions.clone(), clock.clone());
    let login = Login::new(
        users.clone(),
        hasher.clone(),
        sessions.clone(),
        clock.clone(),
        tokens.clone(),
    );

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
        system: SystemState {
            get_summary: GetSystemSummary::new(Arc::new(ProcfsSystemProbe::default())),
            get_metrics: GetSystemMetrics::new(Arc::new(ProcfsMetricsProbe::default())),
            list_processes: ListProcesses::new(Arc::new(ProcfsProcessProbe::default())),
        },
        files,
        terminal: TerminalState {
            open: OpenTerminal::new(Arc::new(PtyShellSpawner::login_shell())),
        },
        network,
        power,
        disks,
        settings,
        gateway: GatewayState {
            list: ListRoutes::new(routes.clone()),
            create: CreateRoute::new(routes.clone()),
            update: UpdateRoute::new(routes.clone()),
            delete: DeleteRoute::new(routes.clone()),
            resolve: ResolveRoute::new(routes),
            // Same limiter as the main sign-in: one budget per client address.
            login,
            logout: Logout::new(sessions),
            authenticate,
            upstreams: Upstreams::default(),
        },
    };
    let gateway = state.gateway.clone();

    // Any path the API does not claim is the web UI; unknown paths get index.html (client routing).
    let web = ServeDir::new(&config.web_dir).fallback(ServeFile::new(config.web_dir.join("index.html")));
    let app = lar_api::router(state).fallback_service(web);
    // Outermost: requests for app host names never reach Lar's own routes.
    let app = lar_api::gateway::front(app, gateway);

    // Background tasks stop when `shutdown` fires, right after the shutdown signal.
    let disk_monitor = disks_monitor::spawn(refresh_disks, disks_monitor::EVERY, shutdown.child_token());
    let sampler = energy_sampler::spawn(record_energy, energy_sampler::EVERY, shutdown.child_token());
    let schedule = power_schedule::spawn(
        get_power_schedule,
        request_power,
        power_clock,
        power_schedule::BOOT_GRACE,
        shutdown.child_token(),
    );

    let listener = tokio::net::TcpListener::bind(config.addr)
        .await
        .with_context(|| format!("bind {}", config.addr))?;
    tracing::info!(addr = %config.addr, "lar listening");
    // Peer addresses feed the sign-in rate limit.
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown({
            let shutdown = shutdown.clone();
            async move {
                let _ = tokio::signal::ctrl_c().await;
                shutdown.cancel();
            }
        })
        .await?;
    // Stops the network watcher; re-applying is idempotent, so stopping it midway is safe.
    shutdown.cancel();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        let _ = tokio::join!(disk_monitor, sampler, schedule);
    })
    .await;
    Ok(())
}
