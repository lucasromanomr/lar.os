//! Composition root. The only crate that knows every layer; it builds the
//! concrete adapters, hands them to use cases and starts the HTTP server.

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use lar_api::AppState;
use lar_application::system::GetSystemSummary;
use lar_infrastructure::system::ProcfsSystemProbe;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let addr: SocketAddr = std::env::var("LAR_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:3000".into())
        .parse()
        .context("LAR_ADDR must look like 0.0.0.0:3000")?;

    let state = AppState {
        get_system_summary: GetSystemSummary::new(Arc::new(ProcfsSystemProbe::default())),
    };

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind {addr}"))?;
    tracing::info!(%addr, "lar listening");
    axum::serve(listener, lar_api::router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
