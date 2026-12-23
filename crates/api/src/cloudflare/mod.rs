//! HTTP side of the Cloudflare Tunnel feature, under `/api/v1/cloudflare`.

mod app_addresses;
mod connect;
mod oauth_disconnect;
mod oauth_finish;
mod oauth_start;
mod publications;
mod tunnel;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::cloudflare::{
    ConnectTunnel, CredentialService, FinishCloudflareOAuth, GetTunnel, ListPublications, Publish,
    RemoveTunnel, SetTunnel, StartCloudflareOAuth, Unpublish,
};

pub use app_addresses::{
    AppAddressChoiceDto, AppAddressDto, AppAddressEnabledBody, AppAddressExampleDto, AppAddressLabelBody,
    AppAddressLabelPreviewDto, AppAddressPreviewQuery, AppAddressReasonDto, AppAddressRowDto,
    AppAddressSetupDto, AppAddressSetupNameDto, AppAddressSetupZoneDto, AppAddressStateDto, AppAddressesDto,
    AppAddressesState, EnableAppAddressesBody,
};
pub use connect::{CLOUDFLARE_API_TOKEN_URL, ConnectTunnelBody, ConnectTunnelDto};
pub use oauth_finish::CloudflareOAuthFinishBody;
pub use oauth_start::{CloudflareOAuthStartBody, CloudflareOAuthStartDto};
pub use publications::{PublicationDto, PublishBody};
pub use tunnel::{CloudflareCredentialDto, ConnectorStateDto, SetTunnelRequest, TunnelDto};

/// Use cases of the Cloudflare Tunnel feature.
#[derive(Debug, Clone)]
pub struct CloudflareState {
    pub get_tunnel: GetTunnel,
    /// Connects using the shared API credential.
    pub connect_tunnel: ConnectTunnel,
    pub set_tunnel: SetTunnel,
    pub remove_tunnel: RemoveTunnel,
    pub list_publications: ListPublications,
    pub publish: Publish,
    pub unpublish: Unpublish,
    /// Management of the automatic wildcard publication.
    pub app_addresses: AppAddressesState,
    /// Browser OAuth and its shared credential service.
    pub oauth: CloudflareOAuthState,
}

/// Use cases for signing in to and disconnecting from Cloudflare.
#[derive(Clone)]
pub struct CloudflareOAuthState {
    /// Starts sign-in and reports whether the build supports it.
    pub start: StartCloudflareOAuth,
    /// Consumes the callback and connects.
    pub finish: FinishCloudflareOAuth,
    /// Removes the saved grant on disconnect.
    pub credentials: CredentialService,
}

impl std::fmt::Debug for CloudflareOAuthState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareOAuthState").finish_non_exhaustive()
    }
}

/// Routes under `/api/v1/cloudflare`.
pub fn routes(state: CloudflareState) -> Router {
    let app_addresses = app_addresses::routes(state.app_addresses.clone());
    Router::new()
        .route("/connect", post(connect::handle))
        .route("/oauth/start", post(oauth_start::handle))
        .route("/oauth/finish", post(oauth_finish::handle))
        .route("/oauth", delete(oauth_disconnect::handle))
        .route(
            "/tunnel",
            get(tunnel::get).put(tunnel::put).delete(tunnel::delete),
        )
        .route(
            "/publications",
            get(publications::list).post(publications::create),
        )
        .route("/publications/{id}", delete(publications::delete))
        .with_state(state)
        .merge(app_addresses)
}
