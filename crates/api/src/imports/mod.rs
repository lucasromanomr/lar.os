//! Imports over HTTP: submit, list, cancel and follow jobs (SSE).

mod cancel;
mod create;
mod events;
mod job_dto;
mod list;

use axum::Router;
use axum::routing::{get, post};
use lar_application::imports::{CancelImport, ListImports, SubmitImport, WatchImport};

pub use create::{CreateImportDto, ImportFilterDto, ImportModeDto, OrganizeDto};
pub use job_dto::{ImportJobDto, ImportStatusDto};

/// Use cases of the imports feature.
#[derive(Debug, Clone)]
pub struct ImportsState {
    pub submit: SubmitImport,
    pub list: ListImports,
    pub cancel: CancelImport,
    pub watch: WatchImport,
}

/// Routes under `/api/v1/imports`.
pub fn routes(state: ImportsState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/{id}/cancel", post(cancel::handle))
        .route("/{id}/events", get(events::handle))
        .with_state(state)
}
