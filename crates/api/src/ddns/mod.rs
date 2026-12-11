//! HTTP side of dynamic DNS, under `/api/v1/ddns`.

mod dto;
mod get;
mod remove;
mod save;
mod sync;

use axum::Router;
use axum::routing::{get, post};
use lar_application::ddns::{GetDdns, RemoveDdns, SaveDdns, SyncDdns};

pub use dto::{DdnsDto, DdnsStatusDto, SaveDdnsDto};

/// Use cases of the DDNS feature.
#[derive(Debug, Clone)]
pub struct DdnsState {
    pub get: GetDdns,
    pub save: SaveDdns,
    pub remove: RemoveDdns,
    pub sync: SyncDdns,
}

/// Routes under `/api/v1/ddns`.
pub fn routes(state: DdnsState) -> Router {
    Router::new()
        .route("/", get(get::get).put(save::put).delete(remove::delete))
        .route("/update", post(sync::post))
        .with_state(state)
}
