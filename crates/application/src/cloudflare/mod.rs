//! Cloudflare Tunnel use cases: the connector, its token, and the host
//! names published through it.

mod app_address_adoption;
mod app_address_tunnel;
mod cleanup_app_public_names;
mod connect_discovery;
mod connect_tunnel;
mod credential_service;
mod credential_worker;
mod disable_app_addresses;
mod edit_app_address;
mod enable_app_addresses;
mod finish_oauth;
mod forget_cloudflare;
mod get_app_address_setup;
mod get_app_addresses;
mod get_tunnel;
mod hand_made_app_addresses;
mod list_public_hosts;
mod list_publications;
mod oauth_pending;
mod plan_app_address_activation;
mod preview_app_address_label;
mod preview_app_addresses;
mod publication_resources;
mod publish;
mod publish_name;
mod remove_tunnel;
mod resolve_tunnel_host;
mod restore_tunnel;
mod set_auto_new_apps;
mod set_tunnel;
mod start_oauth;
mod tunnel_lock;
mod unpublish;

#[cfg(test)]
mod adoption_tests;
#[cfg(test)]
mod app_address_setup_tests;
#[cfg(test)]
mod app_address_tests;
#[cfg(test)]
mod cleanup_app_public_names_tests;
#[cfg(test)]
mod connect_fake;
#[cfg(test)]
mod connect_tests;
#[cfg(test)]
mod discovery_tests;
#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod fake_tunnel_api;
#[cfg(test)]
mod remove_tests;

pub use app_address_tunnel::AppAddressTunnel;
pub use cleanup_app_public_names::CleanupAppPublicNames;
pub use connect_tunnel::{ConnectOutcome, ConnectRequest, ConnectTunnel, TunnelCandidate, TunnelChoice};
pub use credential_service::CredentialService;
pub use credential_worker::CredentialWorker;
pub use disable_app_addresses::DisableAppAddresses;
pub use edit_app_address::EditAppAddress;
pub use enable_app_addresses::{AppAddressConsent, EnableAppAddresses};
pub use finish_oauth::{FinishCloudflareOAuth, OAuthCallback};
pub use forget_cloudflare::ForgetCloudflare;
pub use get_app_address_setup::{AppAddressSetup, GetAppAddressSetup, SetupName, SetupZone};
pub use get_app_addresses::{AppAddressChoice, AppAddressesState, GetAppAddresses};
pub use get_tunnel::{GetTunnel, TunnelOverview};
pub use list_public_hosts::{ListAppPublicHosts, PublicAppHost};
pub use list_publications::ListPublications;
pub use oauth_pending::OAuthPending;
pub use preview_app_address_label::PreviewAppAddressLabel;
pub use preview_app_addresses::{AppAddressExample, PreviewAppAddresses};
pub use publication_resources::PublicationResources;
pub use publish::{Publish, PublishRequest};
pub use remove_tunnel::RemoveTunnel;
pub use resolve_tunnel_host::{ResolveTunnelHost, TunnelAddressView};
pub use restore_tunnel::RestoreTunnel;
pub use set_auto_new_apps::SetAutoNewApps;
pub use set_tunnel::SetTunnel;
pub use start_oauth::StartCloudflareOAuth;
pub use tunnel_lock::TunnelLock;
pub use unpublish::Unpublish;

#[cfg(test)]
mod test_address_names;
