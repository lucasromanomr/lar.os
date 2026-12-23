//! Cloudflare Tunnel: public HTTPS addresses for LarOS and its apps without an
//! open router port, through a `cloudflared` connector LarOS runs.

mod connector;
mod credential;
mod oauth;
mod ports;
mod publication;
mod tunnel_admin;
mod tunnel_origin;
mod tunnel_store;
mod tunnel_token;
mod zone;

pub use connector::{ConnectorState, TunnelConnector};
pub use credential::{
    CloudflareCredential, CloudflareCredentialStore, CredentialKind, CredentialStatus, SavedCredential,
};
pub use oauth::{CloudflareOAuth, OAUTH_SCOPES, OAuthGrant, OAuthTokens, RefreshOutcome, RefreshToken};
pub use ports::{PublicationStore, TunnelApi};
pub use publication::{NewPublication, Publication};
pub use tunnel_admin::{AccountTunnel, AccountZone, TunnelAccount, TunnelAdmin};
pub use tunnel_origin::reaches_laros;
pub use tunnel_store::TunnelStore;
pub use tunnel_token::TunnelToken;
pub use zone::{DnsRecord, Zone, zone_for};
