mod open_socket;
pub(crate) mod same_origin;

use axum::Router;
use axum::routing::get;
use lar_application::terminal::OpenTerminal;

pub use open_socket::{TerminalClientMessage, TerminalServerMessage};

/// Use cases of the terminal feature.
#[derive(Debug, Clone)]
pub struct TerminalState {
    pub open: OpenTerminal,
}

/// Routes under `/api/v1/terminal`.
pub fn routes(state: TerminalState) -> Router {
    Router::new()
        .route("/ws", get(open_socket::handle))
        .with_state(state)
}
