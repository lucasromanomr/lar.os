//! Cloudflare Tunnel adapters: the `cloudflared` container, the saved token,
//! the Cloudflare API used to publish host names, and the publications.

mod cloudflare_oauth_http;
mod cloudflare_tunnel_admin;
mod cloudflare_tunnel_api;
mod docker_connector;
mod ingress_rules;
mod sqlite_app_address_names;
mod sqlite_app_address_store;
mod sqlite_credential_store;
mod sqlite_publication_store;
mod sqlite_tunnel_store;
mod tunnel_admin_http;

#[cfg(test)]
mod tunnel_admin_tests;

pub use cloudflare_tunnel_api::CloudflareTunnelApi;
pub use docker_connector::DockerConnector;
pub use sqlite_app_address_names::SqliteAppAddressNames;
pub use sqlite_app_address_store::SqliteAppAddressStore;
pub use sqlite_publication_store::SqlitePublicationStore;
pub use sqlite_tunnel_store::SqliteTunnelStore;
pub use tunnel_admin_http::CloudflareTunnelAdmin;

pub use cloudflare_oauth_http::{CloudflareOAuthConfig, CloudflareOAuthHttp};
pub use sqlite_credential_store::SqliteCredentialStore;
