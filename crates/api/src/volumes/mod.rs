//! Volumes over HTTP: `GET /api/v1/volumes`.

mod list;

use axum::Router;
use axum::routing::get;
use lar_application::volumes::ListVolumes;

pub use list::{VolumeDto, VolumeKindDto};

/// Use cases of the volumes feature.
#[derive(Debug, Clone)]
pub struct VolumesState {
    pub list: ListVolumes,
}

/// Routes under `/api/v1/volumes`.
pub fn routes(state: VolumesState) -> Router {
    Router::new().route("/", get(list::handle)).with_state(state)
}
