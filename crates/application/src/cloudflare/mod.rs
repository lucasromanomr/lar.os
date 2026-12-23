//! Cloudflare Tunnel use cases: the connector, its token, and the host
//! names published through it.

mod disable_app_addresses;
mod enable_app_addresses;
mod get_app_addresses;
mod get_tunnel;
mod list_publications;
mod publish;
mod remove_tunnel;
mod resolve_tunnel_host;
mod restore_tunnel;
mod set_tunnel;
mod tunnel_lock;
mod unpublish;

#[cfg(test)]
mod app_address_tests;
#[cfg(test)]
mod fake;
#[cfg(test)]
mod fake_tunnel_api;

pub use disable_app_addresses::DisableAppAddresses;
pub use enable_app_addresses::EnableAppAddresses;
pub use get_app_addresses::{AppAddressesState, GetAppAddresses};
pub use get_tunnel::{GetTunnel, TunnelOverview};
pub use list_publications::ListPublications;
pub use publish::{Publish, PublishRequest};
pub use remove_tunnel::RemoveTunnel;
pub use resolve_tunnel_host::ResolveTunnelHost;
pub use restore_tunnel::RestoreTunnel;
pub use set_tunnel::SetTunnel;
pub use tunnel_lock::TunnelLock;
pub use unpublish::Unpublish;
