//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

mod config;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use lar_api::AppState;
use lar_api::auth::AuthState;
use lar_api::files::FilesState;
use lar_api::store::StoreState;
use lar_api::system::SystemState;
use lar_api::terminal::TerminalState;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::files::{
    CreateDirectory, DeleteFromTrash, DownloadFile, ListDirectory, ListTrash, MoveEntry, RenameEntry,
    RestoreFromTrash, TrashEntry, UploadFile,
};
use lar_application::store::{GetStoreApp, GetStoreHome, ListCategories, ListStoreApps, RefreshCatalog};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_application::terminal::OpenTerminal;
use lar_infrastructure::auth::{
    Argon2PasswordHasher, OsTokenSource, SqliteSessionStore, SqliteUserRepository, SystemClock,
};
use lar_infrastructure::files::{LocalFileStore, LocalTrash};
use lar_infrastructure::store::{CasaosCatalogSource, FileCatalogCache};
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
    let store_dir = config.data_dir.join("store");
    let catalog = Arc::new(FileCatalogCache::new(&store_dir));
    let arch = Some(docker_arch().to_owned());
    let store = StoreState {
        home: GetStoreHome::new(catalog.clone(), arch.clone()),
        list_apps: ListStoreApps::new(catalog.clone(), arch.clone()),
        get_app: GetStoreApp::new(catalog.clone()),
        list_categories: ListCategories::new(catalog.clone(), arch),
        refresh: RefreshCatalog::new(
            Arc::new(CasaosCatalogSource::new(
                config.store_url.clone(),
                store_dir,
                CasaosCatalogSource::MAX_BYTES,
            )?),
            catalog,
        ),
    };
    let shutdown = CancellationToken::new();
    let catalog_refresh = tokio::spawn(refresh_catalog_daily(store.refresh.clone(), shutdown.clone()));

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
        store,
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
    shutdown.cancel();
    let _ = catalog_refresh.await;
    Ok(())
}

/// Brings the app catalog up to date at start and every day after. The first
/// pass also loads the copy saved on disk, so the store works offline.
async fn refresh_catalog_daily(refresh: RefreshCatalog, shutdown: CancellationToken) {
    const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);
    let mut ticks = tokio::time::interval(PERIOD);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = shutdown.cancelled() => return,
            _ = ticks.tick() => {}
        }
        tokio::select! {
            () = shutdown.cancelled() => return,
            result = refresh.execute() => match result {
                Ok(out) => tracing::info!(changed = out.changed, apps = out.app_count, "app catalog refreshed"),
                Err(e) => tracing::warn!(error = %e, "app catalog refresh failed; keeping the saved catalog"),
            },
        }
    }
}

/// Docker's name for this machine's CPU, as app catalogs list it.
fn docker_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "arm" => "arm",
        other => other,
    }
}
