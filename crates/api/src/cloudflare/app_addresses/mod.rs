//! Settings for automatic public app addresses.

mod disable;
mod enable;
mod preview;
mod read;
mod setup;

use axum::Router;
use axum::routing::get;
use lar_application::cloudflare::{
    DisableAppAddresses, EnableAppAddresses, GetAppAddressSetup, GetAppAddresses, PreviewAppAddresses,
};

pub use enable::EnableAppAddressesBody;
pub use preview::{AppAddressExampleDto, AppAddressPreviewQuery};
pub use read::{AppAddressChoiceDto, AppAddressDto, AppAddressesDto};
pub use setup::{AppAddressSetupDto, AppAddressSetupNameDto, AppAddressSetupZoneDto};

/// Use cases for reading and changing the wildcard publication.
#[derive(Debug, Clone)]
pub struct AppAddressesState {
    /// Discovers setup prerequisites and suggestions without changing Cloudflare.
    pub setup: GetAppAddressSetup,
    /// Computes local examples for a candidate name.
    pub preview: PreviewAppAddresses,
    /// Reads settings and eligible published or hand-made names.
    pub read: GetAppAddresses,
    /// Enables app addresses after applying the required confirmations.
    pub enable: EnableAppAddresses,
    /// Disables app addresses and removes owned wildcard resources.
    pub disable: DisableAppAddresses,
    /// Trial installations cannot change the public exposure.
    pub trial: bool,
}

pub(super) fn routes(state: AppAddressesState) -> Router {
    Router::new()
        .route("/app-addresses/setup", get(setup::handle))
        .route("/app-addresses/setup/preview", get(preview::handle))
        .route(
            "/app-addresses",
            get(read::handle).put(enable::handle).delete(disable::handle),
        )
        .with_state(state)
}
