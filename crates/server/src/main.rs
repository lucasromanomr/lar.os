//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

mod config;
mod network_watch;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use lar_api::AppState;
use lar_api::auth::AuthState;
use lar_api::files::FilesState;
use lar_api::network::NetworkState;
use lar_api::system::SystemState;
use lar_api::terminal::TerminalState;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::files::{
    CreateDirectory, DeleteFromTrash, DownloadFile, ListDirectory, ListTrash, MoveEntry, RenameEntry,
    RestoreFromTrash, TrashEntry, UploadFile,
};
use lar_application::network::{
    ChangeCoordinator, ConfirmChange, ConnectWifi, DisconnectWifi, ForgetWifi, GetNetworkStatus,
    ListWifiNetworks, ReapplyPrimaryLink, ScanWifi, SetPrimaryLink, SetWifiEnabled,
};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_application::terminal::OpenTerminal;
use lar_infrastructure::auth::{
    Argon2PasswordHasher, OsTokenSource, SqliteSessionStore, SqliteUserRepository, SystemClock,
};
use lar_infrastructure::files::{LocalFileStore, LocalTrash};
use lar_infrastructure::network::{
    NetworkManagerCheckpoints, NetworkManagerControl, NmBus, SqlitePrimaryLinkStore,
};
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

    let users = Arc::new(SqliteUserRepository::new(db.clone()));
    let sessions = Arc::new(SqliteSessionStore::new(db));
    let hasher = Arc::new(Argon2PasswordHasher);
    let clock = Arc::new(SystemClock);
    let tokens = Arc::new(OsTokenSource);
    let authenticate = Authenticate::new(sessions.clone(), clock.clone());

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
            login: Login::new(users, hasher, sessions.clone(), clock, tokens),
            logout: Logout::new(sessions),
            authenticate,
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
    };

    // Any path the API does not claim is the web UI; unknown paths get index.html (client routing).
    let web = ServeDir::new(&config.web_dir).fallback(ServeFile::new(config.web_dir.join("index.html")));
    let app = lar_api::router(state).fallback_service(web);

    let listener = tokio::net::TcpListener::bind(config.addr)
        .await
        .with_context(|| format!("bind {}", config.addr))?;
    tracing::info!(addr = %config.addr, "lar listening");
    // Peer addresses feed the sign-in rate limit.
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    // Stops the network watcher; re-applying is idempotent, so stopping it midway is safe.
    shutdown.cancel();
    Ok(())
}
