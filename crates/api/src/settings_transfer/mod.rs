//! Routes under `/api/v1/settings-transfer`: the settings as a password-protected file, out and in.

mod export;
mod import;

use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::post;
use lar_application::settings_transfer::{ExportSettings, ImportSettings};
use lar_domain::settings_transfer::MAX_FILE_BYTES;

pub use export::{ExportSettingsDto, ExportedSettingsDto};
pub use import::{ImportSettingsDto, ImportedSettingsDto};

/// Use cases of the settings transfer.
#[derive(Debug, Clone)]
pub struct SettingsTransferState {
    pub export: ExportSettings,
    pub import: ImportSettings,
    /// Wait between answering an import and restarting, so the answer reaches the client.
    pub restart_delay: Duration,
}

/// Routes under `/api/v1/settings-transfer`.
pub fn routes(state: SettingsTransferState) -> Router {
    Router::new()
        .route("/export", post(export::handle))
        // The file travels as base64 inside JSON: a third larger than the file itself.
        .route(
            "/import",
            post(import::handle).layer(DefaultBodyLimit::max(MAX_FILE_BYTES / 3 * 4 + 64 * 1024)),
        )
        .with_state(state)
}
