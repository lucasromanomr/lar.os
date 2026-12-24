//! Settings for automatic public app addresses.

mod app_row;
mod disable;
mod enable;
mod preview;
mod preview_label;
mod read;
mod reset_label;
mod set_enabled;
mod set_label;
mod set_new_apps;
mod setup;

use crate::error::ApiError;
use axum::{
    Router,
    extract::{Request, State},
    middleware::{self, Next},
    response::Response,
    routing::{get, post, put},
};
use lar_application::cloudflare::{
    DisableAppAddresses, EditAppAddress, EnableAppAddresses, GetAppAddressSetup, GetAppAddresses,
    PreviewAppAddressLabel, PreviewAppAddresses, SetAutoNewApps,
};
use lar_domain::DomainError;

pub use app_row::{AppAddressReasonDto, AppAddressRowDto, AppAddressStateDto};
pub use enable::EnableAppAddressesBody;
pub use preview::{AppAddressExampleDto, AppAddressPreviewQuery};
pub use preview_label::AppAddressLabelPreviewDto;
pub use read::{AppAddressChoiceDto, AppAddressDto, AppAddressesDto};
pub use set_enabled::AppAddressEnabledBody;
pub use set_label::AppAddressLabelBody;
pub use set_new_apps::AppAddressNewAppsBody;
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
    /// Local edits for an app address.
    pub edit: EditAppAddress,
    /// Checks a custom name without saving.
    pub preview_label: PreviewAppAddressLabel,
    /// Enables app addresses after applying the required confirmations.
    pub enable: EnableAppAddresses,
    /// Changes the install default without changing installed apps.
    pub set_auto_new_apps: SetAutoNewApps,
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
        .route(
            "/app-addresses/{app_id}/label",
            put(set_label::handle).delete(reset_label::handle),
        )
        .route("/app-addresses/new-apps", put(set_new_apps::handle))
        .route("/app-addresses/{app_id}/enabled", put(set_enabled::handle))
        .route(
            "/app-addresses/{app_id}/label/preview",
            post(preview_label::handle),
        )
        .route_layer(middleware::from_fn_with_state(state.trial, exclude_trial))
        .with_state(state)
}

async fn exclude_trial(State(trial): State<bool>, req: Request, next: Next) -> Result<Response, ApiError> {
    if trial {
        return Err(DomainError::TrialMode.into());
    }
    Ok(next.run(req).await)
}
