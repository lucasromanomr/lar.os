use axum::extract::State;
use axum::http::StatusCode;

use super::SystemState;

/// `POST /api/v1/system/restart`: `202`, then the LarOS service restarts after
/// `restart_delay`, in a task of its own so the answer reaches the client first.
/// The apps' containers keep running.
pub async fn handle(State(state): State<SystemState>) -> StatusCode {
    let delay = state.restart_delay;
    let restart = state.restart_server.clone();
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        restart.execute();
    });
    StatusCode::ACCEPTED
}
