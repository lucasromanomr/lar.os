mod get_addresses;
mod get_metrics;
mod get_summary;
mod list_processes;
mod stream_metrics;

use axum::Router;
use axum::routing::get;
use lar_application::system::{GetServerAddresses, GetSystemMetrics, GetSystemSummary, ListProcesses};
use tokio_util::sync::CancellationToken;

/// Use cases of the system feature.
#[derive(Debug, Clone)]
pub struct SystemState {
    pub get_summary: GetSystemSummary,
    pub get_metrics: GetSystemMetrics,
    pub list_processes: ListProcesses,
    /// Names and IPs of this server, for opening saved addresses through the current one.
    pub get_addresses: GetServerAddresses,
    /// Fires on server shutdown so open metric streams end and the drain can finish.
    pub shutdown: CancellationToken,
    /// Whether LarOS runs in trial mode (`LAR_TRIAL`), reported in the summary
    /// so the UI can explain why machine-wide actions are refused.
    pub trial: bool,
}

/// Routes under `/api/v1/system`, bound to this feature's own state so tests
/// and other features never need the whole `AppState`.
pub fn routes(state: SystemState) -> Router {
    Router::new()
        .route("/summary", get(get_summary::handle))
        .route("/metrics", get(get_metrics::handle))
        .route("/addresses", get(get_addresses::handle))
        .route("/processes", get(list_processes::handle))
        .route("/stream", get(stream_metrics::handle))
        .with_state(state)
}
