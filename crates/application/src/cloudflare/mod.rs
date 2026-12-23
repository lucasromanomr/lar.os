//! Cloudflare Tunnel use cases: the connector, its token, and the host
//! names published through it.

mod app_address_adoption;
mod app_address_tunnel;
mod connect_discovery;
mod connect_tunnel;
mod disable_app_addresses;
mod enable_app_addresses;
mod get_app_address_setup;
mod get_app_addresses;
mod get_tunnel;
mod list_public_hosts;
mod list_publications;
mod plan_app_address_activation;
mod preview_app_addresses;
mod publish;
mod publish_name;
mod remove_tunnel;
mod resolve_tunnel_host;
mod restore_tunnel;
mod set_tunnel;
mod tunnel_lock;
mod unpublish;

#[cfg(test)]
mod adoption_tests;
#[cfg(test)]
mod app_address_setup_tests;
#[cfg(test)]
mod app_address_tests;
#[cfg(test)]
mod connect_fake;
#[cfg(test)]
mod connect_tests;
#[cfg(test)]
mod discovery_tests;
#[cfg(test)]
mod fake;
#[cfg(test)]
mod fake_tunnel_api;
#[cfg(test)]
mod remove_tests;

pub use app_address_tunnel::AppAddressTunnel;
pub use connect_tunnel::{ConnectOutcome, ConnectRequest, ConnectTunnel, TunnelCandidate, TunnelChoice};
pub use disable_app_addresses::DisableAppAddresses;
pub use enable_app_addresses::{AppAddressConsent, EnableAppAddresses};
pub use get_app_address_setup::{AppAddressSetup, GetAppAddressSetup, SetupName, SetupZone};
pub use get_app_addresses::{AppAddressChoice, AppAddressesState, GetAppAddresses};
pub use get_tunnel::{GetTunnel, TunnelOverview};
pub use list_public_hosts::{ListAppPublicHosts, PublicAppHost};
pub use list_publications::ListPublications;
pub use preview_app_addresses::{AppAddressExample, PreviewAppAddresses};
pub use publish::{Publish, PublishRequest};
pub use remove_tunnel::RemoveTunnel;
pub use resolve_tunnel_host::ResolveTunnelHost;
pub use restore_tunnel::RestoreTunnel;
pub use set_tunnel::SetTunnel;
pub use tunnel_lock::TunnelLock;
pub use unpublish::Unpublish;
