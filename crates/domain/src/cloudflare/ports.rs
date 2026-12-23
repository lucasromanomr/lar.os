//! Ports for publishing through the tunnel: the Cloudflare API and storage.
//! The API token itself is the one saved for the DNS-01 challenge
//! (`certificates::AcmeSettingsStore`).

use async_trait::async_trait;

use super::{DnsRecord, NewPublication, Publication, TunnelToken, Zone};
use crate::DomainError;
use crate::certificates::ApiToken;

/// A remote ingress entry, including hand-written rules outside LarOS's publications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngressRule {
    /// Absent for the catch-all. A name can be a wildcard.
    pub hostname: Option<String>,
    /// The origin service Cloudflare sends matching requests to.
    pub service: String,
}

/// Port: the parts of the Cloudflare API publishing uses. `token` is the API
/// token; `tunnel` says which account and tunnel.
#[async_trait]
pub trait TunnelApi: Send + Sync {
    /// Zones the token can see (proves "DNS: Edit" reach, not the permission).
    async fn zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError>;
    /// Fails with `Invalid` when the token cannot read the tunnel's configuration.
    async fn check_tunnel(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<(), DomainError>;
    /// Open connections between the connector and Cloudflare.
    async fn connections(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<u32, DomainError>;
    /// Adds (or replaces) the ingress rule for `hostname`, keeping the catch-all last.
    async fn add_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError>;
    /// Removes the ingress rule for `hostname`; a missing one is fine.
    async fn remove_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
    ) -> Result<(), DomainError>;
    /// Reads the ingress names and services for the activation lockout check.
    async fn ingress(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<Vec<IngressRule>, DomainError>;
    /// Adds a wildcard below the named rules, or reuses a compatible rule. Returns
    /// whether LarOS created it. An incompatible existing rule is an error.
    async fn ensure_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<bool, DomainError>;
    /// Removes the unmodified wildcard rule created by LarOS. Returns whether it was removed.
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
    /// Creates a proxied `CNAME` and returns its id.
    async fn create_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError>;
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
