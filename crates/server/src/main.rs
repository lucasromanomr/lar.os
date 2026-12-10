//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

mod config;
mod https;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use lar_api::AppState;
use lar_api::auth::AuthState;
use lar_api::certificates::CertificatesState;
use lar_api::files::FilesState;
use lar_api::gateway::{GatewayState, Upstreams};
use lar_api::system::SystemState;
use lar_api::terminal::TerminalState;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::certificates::{
    ActivateStoredCertificates, DisableLocalHttps, EnableLocalHttps, GetLocalCa, ListCertificates,
    LocalIssuer, RenewLocalCertificate,
};
use lar_application::files::{
    CreateDirectory, DeleteFromTrash, DownloadFile, ListDirectory, ListTrash, MoveEntry, RenameEntry,
    RestoreFromTrash, TrashEntry, UploadFile,
};
use lar_application::gateway::{CreateRoute, DeleteRoute, ListRoutes, ResolveRoute, UpdateRoute};
use lar_application::system::{GetSystemMetrics, GetSystemSummary, ListProcesses};
use lar_application::terminal::OpenTerminal;
use lar_infrastructure::auth::{
    Argon2PasswordHasher, OsTokenSource, SqliteSessionStore, SqliteUserRepository, SystemClock,
};
use lar_infrastructure::certificates::{
    RcgenAuthority, RustlsCertificates, SqliteCertificateStore, SystemNetworkIdentity,
};
use lar_infrastructure::files::{LocalFileStore, LocalTrash};
use lar_infrastructure::gateway::SqliteRouteRepository;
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
    let users = Arc::new(SqliteUserRepository::new(db.clone()));
    let routes = Arc::new(SqliteRouteRepository::new(db.clone()));
    let cert_store = Arc::new(SqliteCertificateStore::open(
        db.clone(),
        config.data_dir.join("certificates"),
    )?);
    let serving = Arc::new(RustlsCertificates::default());
    let network = Arc::new(SystemNetworkIdentity);
    let local_issuer = LocalIssuer::new(
        Arc::new(RcgenAuthority),
        cert_store.clone(),
        serving.clone(),
        network.clone(),
        Arc::new(SystemClock),
    );
    for (id, e) in ActivateStoredCertificates::new(cert_store.clone(), serving.clone())
        .execute()
        .await?
    {
        tracing::warn!(%id, error = %e, "stored certificate not served");
    }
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
        certificates: CertificatesState {
            list: ListCertificates::new(cert_store.clone()),
            enable_local: EnableLocalHttps::new(local_issuer.clone()),
            disable_local: DisableLocalHttps::new(cert_store.clone(), serving.clone()),
            local_ca: GetLocalCa::new(cert_store, network),
        },
    };
    let gateway = state.gateway.clone();
    let shutdown = CancellationToken::new();
    spawn_local_renewal(RenewLocalCertificate::new(local_issuer), shutdown.clone());

    // Any path the API does not claim is the web UI; unknown paths get index.html (client routing).
    let web = ServeDir::new(&config.web_dir).fallback(ServeFile::new(config.web_dir.join("index.html")));
    let app = lar_api::router(state).fallback_service(web);
    // Outermost: requests for app host names never reach Lar's own routes.
    let app = lar_api::gateway::front(app, gateway);

    let https = match config.https_addr {
        Some(addr) => Some(tokio::spawn(https::serve(
            addr,
            serving.server_config()?,
            app.clone(),
            shutdown.clone(),
        ))),
        None => None,
    };

    let listener = tokio::net::TcpListener::bind(config.addr)
        .await
        .with_context(|| format!("bind {}", config.addr))?;
    tracing::info!(addr = %config.addr, "lar listening");
    let stop = shutdown.clone();
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        stop.cancel();
    });
    // Peer addresses feed the sign-in rate limit.
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown.clone().cancelled_owned())
        .await?;
    shutdown.cancel();
    if let Some(https) = https {
        https.await??;
    }
    Ok(())
}

/// Checks the local certificate every hour: new addresses or a near end re-issue it.
fn spawn_local_renewal(renew: RenewLocalCertificate, shutdown: CancellationToken) {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                _ = every.tick() => match renew.execute().await {
                    Ok(true) => tracing::info!("local certificate renewed"),
                    Ok(false) => {}
                    Err(e) => tracing::warn!(error = %e, "local certificate renewal failed"),
                },
            }
        }
    });
}
