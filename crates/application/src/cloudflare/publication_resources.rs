//! Ownership checks for the remote resources recorded by publications.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{Publication, PublicationStore, TunnelApi, TunnelToken};

/// Shares the publication inventory and its Cloudflare API between removal use cases.
#[derive(Clone)]
pub struct PublicationResources {
    pub(super) api: Arc<dyn TunnelApi>,
    pub(super) store: Arc<dyn PublicationStore>,
}

impl std::fmt::Debug for PublicationResources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PublicationResources").finish_non_exhaustive()
    }
}

impl PublicationResources {
    /// Uses the same API and store as publishing.
    pub fn new(api: Arc<dyn TunnelApi>, store: Arc<dyn PublicationStore>) -> Self {
        Self { api, store }
    }

    pub(super) async fn delete_dns(
        &self,
        token: &ApiToken,
        tunnel: Option<&TunnelToken>,
        publication: &Publication,
    ) -> Result<(), DomainError> {
        if let Some(id) = &publication.dns_record_id {
            delete_owned_dns(
                &*self.api,
                token,
                tunnel,
                &publication.zone_id,
                id,
                publication.hostname.as_str(),
            )
            .await?;
        }
        Ok(())
    }
}

pub(super) async fn delete_owned_dns(
    api: &dyn TunnelApi,
    token: &ApiToken,
    tunnel: Option<&TunnelToken>,
    zone: &str,
    id: &str,
    hostname: &str,
) -> Result<(), DomainError> {
    let (name, record) = match api.record_by_id(token, zone, id).await {
        Ok(record) => record,
        Err(DomainError::NotFound(_)) => return Ok(()),
        Err(error) => return Err(error),
    };
    let target = record
        .content
        .strip_suffix('.')
        .unwrap_or(&record.content)
        .to_ascii_lowercase();
    if record.id == id
        && record.kind == "CNAME"
        && name
            .strip_suffix('.')
            .unwrap_or(&name)
            .eq_ignore_ascii_case(hostname)
        && target.ends_with(".cfargotunnel.com")
        && tunnel.is_none_or(|tunnel| target.eq_ignore_ascii_case(&tunnel.cname_target()))
    {
        match api.delete_record(token, zone, id).await {
            Ok(()) | Err(DomainError::NotFound(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
