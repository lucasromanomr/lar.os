//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

mod backup_check;
mod config;
mod migrate;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use lar_api::AppState;
use lar_api::auth::AuthState;
use lar_api::files::FilesState;
use lar_api::gateway::{GatewayState, Upstreams};
use lar_api::migration::MigrationState;
use lar_api::settings::SettingsState;
use lar_api::system::SystemState;
use lar_api::terminal::TerminalState;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::files::{
    CreateDirectory, DeleteFromTrash, DownloadFile, ListDirectory, ListTrash, MoveEntry, RenameEntry,
    RestoreFromTrash, TrashEntry, UploadFile,
};
use lar_application::gateway::{CreateRoute, DeleteRoute, ListRoutes, ResolveRoute, UpdateRoute};
use lar_application::migration::PreviewMigration;
use lar_application::settings::{GetSettings, GetWallpaper, UpdateSettings, UploadWallpaper};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_application::terminal::OpenTerminal;
use lar_infrastructure::auth::{
    Argon2PasswordHasher, OsTokenSource, SqliteSessionStore, SqliteUserRepository, SystemClock,
};
use lar_infrastructure::files::{LocalFileStore, LocalTrash};
use lar_infrastructure::gateway::SqliteRouteRepository;
use lar_infrastructure::migration::HomeioSource;
use lar_infrastructure::settings::{HostTimezone, LocalWallpaperStore, SqliteSettingsStore};
use lar_infrastructure::system::{ProcfsMetricsProbe, ProcfsProcessProbe, ProcfsSystemProbe};
use lar_infrastructure::terminal::PtyShellSpawner;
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

    // `lar migrate <source> [--apply]` runs a migration instead of the server.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "migrate") {
        return migrate::run(&args[1..], &config, SqliteUserRepository::new(db)).await;
    }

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
    let users = Arc::new(SqliteUserRepository::new(db.clone()));
    let migration = MigrationState {
        preview_homeio: PreviewMigration::new(Arc::new(HomeioSource::new(&config.homeio_env)), users.clone()),
    };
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
        migration,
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
    Ok(())
}
