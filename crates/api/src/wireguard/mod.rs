//! Routes under `/api/v1/wireguard`: LarOS's own WireGuard VPN in Settings >
//! Remote access (`docs/features/wireguard.md`).

mod create_client;
mod delete_client;
mod download_config;
mod dto;
mod get;
mod install;
mod set_client;
mod update;

use axum::Router;
use axum::routing::{get, patch, post};
use lar_application::wireguard::{
    ConfigureServer, CreateClient, DeleteClient, GetClientFile, GetWireguard, InstallWireguardTools,
    SetClientEnabled,
};

pub use create_client::WireguardNewClientRequest;
pub use download_config::WireguardClientConfigDto;
pub use dto::{WireguardClientDto, WireguardNeighbourDto, WireguardServerDto, WireguardStatusDto};
pub use set_client::WireguardClientSwitchRequest;
pub use update::WireguardSettingsRequest;

/// Use cases of the WireGuard feature.
#[derive(Debug, Clone)]
pub struct WireguardState {
    pub get: GetWireguard,
    pub configure: ConfigureServer,
    pub install: InstallWireguardTools,
    pub create_client: CreateClient,
    pub set_client: SetClientEnabled,
    pub delete_client: DeleteClient,
    pub client_file: GetClientFile,
}

/// Routes under `/api/v1/wireguard`.
pub fn routes(state: WireguardState) -> Router {
    Router::new()
        .route("/", get(get::handle).put(update::handle))
        .route("/install", post(install::handle))
        .route("/clients", post(create_client::handle))
        .route(
            "/clients/{id}",
            patch(set_client::handle).delete(delete_client::handle),
        )
        .route("/clients/{id}/config", get(download_config::handle))
        .with_state(state)
}
