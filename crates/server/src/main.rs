//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

mod config;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use lar_api::AppState;
use lar_api::apps::AppsState;
use lar_api::auth::AuthState;
use lar_api::files::FilesState;
use lar_api::store::StoreState;
use lar_api::system::SystemState;
use lar_api::terminal::TerminalState;
use lar_application::apps::{
    ControlApp, ControlContainer, FollowContainerLogs, GetContainerLogs, GetInstallStatus, InstallApp,
    InstallPorts, ListContainers, ListInstalledApps, UninstallApp, UpdateApp,
};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::files::{
    CreateDirectory, DeleteFromTrash, DownloadFile, ListDirectory, ListTrash, MoveEntry, RenameEntry,
    RestoreFromTrash, TrashEntry, UploadFile,
};
use lar_application::store::{GetStoreApp, ListCatalog, RefreshCatalog};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_application::terminal::OpenTerminal;
use lar_domain::apps::{AppRepository, InstallDefaults};
use lar_domain::store::CatalogStore;
use lar_infrastructure::apps::{
    DockerCliEngine, DockerComposeCli, LocalAppFiles, SqliteAppRepository, TokioTaskRunner, docker_arch,
    host_timezone,
};
use lar_infrastructure::auth::{
    Argon2PasswordHasher, OsTokenSource, SqliteSessionStore, SqliteUserRepository, SystemClock,
};
use lar_infrastructure::files::{LocalFileStore, LocalTrash};
use lar_infrastructure::store::{CasaosArchiveSource, JsonCatalogStore};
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
    let (apps, store) = apps_and_store(&config, db.clone()).await?;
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
        apps,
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
    Ok(())
}

/// Docker apps and the store. Downloads the catalog in the background when none is saved yet.
async fn apps_and_store(
    config: &config::Config,
    db: lar_infrastructure::SqlitePool,
) -> anyhow::Result<(AppsState, StoreState)> {
    let store_dir = config.data_dir.join("store");
    let catalog = Arc::new(JsonCatalogStore::open(&store_dir).await?);
    let source = Arc::new(CasaosArchiveSource::new(config.store_url.clone(), store_dir)?);
    let refresh = RefreshCatalog::new(source, catalog.clone());
    if catalog.current().apps.is_empty() {
        let first = refresh.clone();
        tokio::spawn(async move {
            if let Err(e) = first.execute().await {
                tracing::warn!(error = %e, "store catalog download failed; the store stays empty until a refresh");
            }
        });
    }

    let engine = Arc::new(DockerCliEngine::default());
    let compose = Arc::new(DockerComposeCli::default());
    let files = Arc::new(LocalAppFiles::new(
        &config.data_dir.join("apps"),
        &config.files_root,
    )?);
    let repo = Arc::new(SqliteAppRepository::new(db));
    repo.fail_unfinished().await?;
    let tasks = Arc::new(TokioTaskRunner);
    let arch = docker_arch();
    let defaults = InstallDefaults {
        arch: arch.into(),
        puid: 1000,
        pgid: 1000,
        tz: host_timezone(),
        reserved_ports: vec![config.addr.port()],
    };
    let install = InstallApp::new(
        InstallPorts {
            catalog: catalog.clone(),
            engine: engine.clone(),
            compose: compose.clone(),
            files: files.clone(),
            repo: repo.clone(),
            tasks: tasks.clone(),
        },
        defaults,
    );
    let apps = AppsState {
        list: ListInstalledApps::new(engine.clone(), repo.clone()),
        list_containers: ListContainers::new(engine.clone()),
        control_app: ControlApp::new(engine.clone()),
        control_container: ControlContainer::new(engine.clone()),
        logs: GetContainerLogs::new(engine.clone()),
        follow_logs: FollowContainerLogs::new(engine.clone()),
        install,
        status: GetInstallStatus::new(repo.clone()),
        update: UpdateApp::new(compose.clone(), files.clone(), repo.clone(), tasks),
        uninstall: UninstallApp::new(engine, compose, files, repo),
    };
    let store = StoreState {
        list: ListCatalog::new(catalog.clone(), arch),
        get: GetStoreApp::new(catalog),
        refresh,
    };
    Ok((apps, store))
}
