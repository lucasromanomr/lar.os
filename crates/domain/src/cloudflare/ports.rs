//! Ports for publishing through the tunnel: the Cloudflare API and storage.
//! The API token itself is the one saved for the DNS-01 challenge
//! (`certificates::AcmeSettingsStore`).

use async_trait::async_trait;

use super::{DnsRecord, NewPublication, Publication, TunnelToken, Zone};
use crate::DomainError;
use crate::certificates::ApiToken;
use crate::gateway::Hostname;

/// A remote ingress entry, including hand-written rules outside LarOS's publications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngressRule {
    /// Absent for the catch-all. A name can be a wildcard.
    pub hostname: Option<String>,
    /// The origin service Cloudflare sends matching requests to.
    pub service: String,
    /// A per-rule or global upstream Host override makes adoption unsafe.
    pub rewrites_host: bool,
    /// The complete original rule and its position, kept only for activation and undo.
    pub snapshot: IngressSnapshot,
}

/// Opaque adapter state for comparing and restoring one ingress entry.
#[derive(Clone, PartialEq, Eq)]
pub struct IngressSnapshot {
    /// Index in Cloudflare's ordered rule list.
    pub position: usize,
    /// Opaque original rule content. It must not be logged or shown to the user.
    pub original: String,
}

impl std::fmt::Debug for IngressSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IngressSnapshot")
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

/// An exact, conditional ingress edit for creating a name. Its contents stay inside the adapter.
#[derive(Clone)]
pub struct NewIngress {
    /// Original ingress list, absent when the configuration has no ingress key yet.
    pub before: Option<String>,
    /// Ingress list with the new name, before the wildcard is added.
    pub after: String,
}

impl std::fmt::Debug for NewIngress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewIngress").finish_non_exhaustive()
    }
}

/// Status fields returned together by the Cloudflare tunnel detail endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelDetails {
    /// The tunnel's display name when the API includes it.
    pub name: Option<super::CloudflareDisplayName>,
    /// Open connections between the connector and Cloudflare.
    pub connections: u32,
}

/// Port: the parts of the Cloudflare API publishing uses. `token` is the API
/// token; `tunnel` says which account and tunnel.
#[async_trait]
pub trait TunnelApi: Send + Sync {
    /// Zones the token can see (proves "DNS: Edit" reach, not the permission).
    async fn zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError>;
    /// All pages of visible zones for guided setup.
    async fn setup_zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        self.zones(token).await
    }
    /// Fails with `Invalid` when the token cannot read the tunnel's configuration.
    async fn check_tunnel(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<(), DomainError>;
    /// Reads the tunnel name and open connection count in one request.
    async fn details(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<TunnelDetails, DomainError>;
    /// Distinct connected clients, independent of how many edge connections each opened.
    async fn connected_clients(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<usize, DomainError>;
    /// Adds (or replaces) the ingress rule for `hostname`, keeping the catch-all last.
    async fn add_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError>;
    /// Removes only the unmodified, pathless ingress rule for this name and service.
    async fn remove_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError>;
    /// Reads the ingress names and services for the activation lockout check.
    async fn ingress(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<Vec<IngressRule>, DomainError>;
    /// Checks the wildcard against the current configuration, including a proposed specific name.
    /// A proposed name must be unused. Returns a conditional edit when a name is proposed.
    async fn plan_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        name: Option<&Hostname>,
        wildcard: &str,
        service: &str,
    ) -> Result<Option<NewIngress>, DomainError>;
    /// Applies the planned edit only while the original ingress list still matches.
    async fn create_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError>;
    /// Reverts the exact ingress edit after any wildcard created by this call is removed.
    async fn undo_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError>;
    /// Changes only the service of the unmodified rule at its original position.
    async fn adopt_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        host: &Hostname,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError>;
    /// Restores the saved rule if the adoption was applied. Already restored is fine.
    async fn restore_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError>;
    /// Adds a wildcard below the named rules, or reuses a compatible rule. Returns
    /// whether LarOS created it. An incompatible existing rule is an error.
    async fn ensure_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<bool, DomainError>;
    /// Removes the unmodified wildcard rule created by LarOS. Returns whether it was removed,
    /// or `NotFound` if the tunnel itself is gone.
    async fn remove_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<bool, DomainError>;
    /// The record named `name` in the zone, of any type.
    async fn find_record(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
    ) -> Result<Option<DnsRecord>, DomainError>;
    /// Reads the current name and contents of one record, or returns `NotFound`.
    async fn record_by_id(
        &self,
        token: &ApiToken,
        zone_id: &str,
        record_id: &str,
    ) -> Result<(String, DnsRecord), DomainError>;
    /// All records at the name, for setup's no-overwrite preflight.
    async fn records_at(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
    ) -> Result<Vec<DnsRecord>, DomainError>;
    /// Creates a proxied `CNAME` and returns its id.
    async fn create_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError>;
    /// Creates a setup CNAME with ownership that can be checked if the response is lost.
    async fn create_setup_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        self.create_cname(token, zone_id, name, target).await
    }
    /// Deletes a record; a missing one is fine.
    async fn delete_record(
        &self,
        token: &ApiToken,
        zone_id: &str,
        record_id: &str,
    ) -> Result<(), DomainError>;
}

/// Port: stored publications (`cloudflare_publications`).
#[async_trait]
pub trait PublicationStore: Send + Sync {
    /// Every publication, oldest first.
    async fn list(&self) -> Result<Vec<Publication>, DomainError>;
    /// `Conflict` when the host name is already published.
    async fn insert(&self, new: NewPublication) -> Result<Publication, DomainError>;
    /// `NotFound` when `id` does not exist.
    async fn delete(&self, id: i64) -> Result<(), DomainError>;
}
