//! Cloudflare Tunnel: public HTTPS addresses for LarOS and its apps without an
//! open router port, through a `cloudflared` connector LarOS runs.

mod app_address_directory;
mod app_address_ingress;
mod app_address_label;
mod app_address_names;
mod app_address_scope;
mod app_address_store;
mod connector;
mod credential;
mod display_name;
mod oauth;
mod ports;
mod publication;
mod tunnel_admin;
mod tunnel_host;
mod tunnel_origin;
mod tunnel_store;
mod tunnel_token;
mod zone;

pub use app_address_directory::{
    AppAddressDirectory, AppAddressEntry, AppAddressReason, AppAddressState, app_address_directory,
    app_http_port,
};
pub use app_address_ingress::{is_laros_origin, names_host, unpublished_origin_names};
pub use app_address_label::AppAddressLabel;
pub use app_address_names::{
    AppAddressChange, AppAddressNames, AppAddressPreference, AppAddressSnapshot, address_taken,
};
pub use app_address_scope::AppAddressScope;
pub use app_address_store::{AppAddressSettings, AppAddressStore};
pub use connector::{ConnectorState, TunnelConnector};
pub use credential::{
    CloudflareCredential, CloudflareCredentialStore, CredentialKind, CredentialStatus, SavedCredential,
};
pub use display_name::CloudflareDisplayName;
pub use oauth::{CloudflareOAuth, OAUTH_SCOPES, OAuthGrant, OAuthTokens, RefreshOutcome, RefreshToken};
pub use ports::{IngressRule, IngressSnapshot, NewIngress, PublicationStore, TunnelApi, TunnelDetails};
pub use publication::{NewPublication, Publication};
pub use tunnel_admin::{AccountTunnel, AccountZone, TunnelAccount, TunnelAdmin};
pub use tunnel_host::{
    AppAddress, TunnelHost, parse_tunnel_host, publication_route_unavailable, resolve_tunnel_host,
};
pub use tunnel_origin::reaches_laros;
pub use tunnel_store::{SavedTunnel, TunnelStore};
pub use tunnel_token::TunnelToken;
pub use zone::{DnsRecord, Zone, zone_for};
