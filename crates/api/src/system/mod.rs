mod get_addresses;
mod get_history;
mod get_metrics;
mod get_summary;
mod list_processes;
mod read_logs;
mod restart;
mod stream_metrics;

use std::time::Duration;

use axum::Router;
use axum::routing::{get, post};
use lar_application::system::{
    GetHistory, GetServerAddresses, GetSystemMetrics, GetSystemSummary, ListProcesses, ReadJournal,
    RestartServer,
};
use tokio_util::sync::CancellationToken;

/// Use cases of the system feature.
#[derive(Debug, Clone)]
pub struct SystemState {
    pub get_summary: GetSystemSummary,
    pub get_metrics: GetSystemMetrics,
    pub list_processes: ListProcesses,
    /// Usage of the last hour, day or week, recorded once a minute.
    pub get_history: GetHistory,
    /// Names and IPs of this server, for opening saved addresses through the current one.
    pub get_addresses: GetServerAddresses,
    /// Reads the LarOS service's, the kernel's or the machine's journal (Settings > Advanced).
    pub read_journal: ReadJournal,
    /// Restarts the LarOS service (Settings > Advanced > Diagnostics).
    pub restart_server: RestartServer,
    /// Wait between answering a restart and starting it, so the answer reaches the client.
    pub restart_delay: Duration,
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
        .route("/history", get(get_history::handle))
        .route("/processes", get(list_processes::handle))
        .route("/stream", get(stream_metrics::handle))
        .route("/logs", get(read_logs::handle))
        .route("/restart", post(restart::handle))
        .with_state(state)
}
