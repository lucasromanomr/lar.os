//! Checks and compensates the conversion of one hand-made public LarOS name.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    ConnectorState, IngressRule, IngressSnapshot, NewPublication, PublicationStore, TunnelConnector,
    TunnelToken,
};
use lar_domain::gateway::Hostname;

use super::AppAddressTunnel;

/// Progress saved before each adoption write so a rejected response can be undone.
#[derive(Default)]
pub(super) struct AdoptionProgress {
    pub publication: Option<i64>,
    pub rewrite: Option<IngressSnapshot>,
}

#[derive(Clone)]
pub(super) struct AdoptAppAddress {
    pub remote: AppAddressTunnel,
    pub connector: Arc<dyn TunnelConnector>,
    pub publications: Arc<dyn PublicationStore>,
}

impl AdoptAppAddress {
    pub async fn check(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        host: &Hostname,
        zone: &str,
        rule: &IngressRule,
    ) -> Result<(), DomainError> {
        if rule.rewrites_host {
            return Err(DomainError::conflict(
                "app_addresses_ingress_host_override",
                "the LarOS ingress rule overrides the origin host header",
            )
            .with("host", host));
        }
        if !self.remote.supports_loopback() {
            return Err(DomainError::conflict(
                "app_addresses_http_loopback_unavailable",
                "the LarOS HTTP listener must accept loopback connections before adopting this name",
            ));
        }
        if self.connector.state().await? != ConnectorState::Running {
            return Err(DomainError::conflict(
                "app_addresses_connector_not_running",
                "start the LarOS tunnel connector before adopting this name",
            ));
        }
        match self.remote.api.connected_clients(token, tunnel).await? {
            1 => {}
            0 => {
                return Err(DomainError::conflict(
                    "app_addresses_connector_disconnected",
                    "wait for the LarOS tunnel connector to connect before adopting this name",
                ));
            }
            _ => {
                return Err(DomainError::conflict(
                    "app_addresses_multiple_connectors",
                    "disconnect the other tunnel connectors before moving this LarOS name to loopback",
                ));
            }
        }
        let target = tunnel.cname_target();
        let record = self.remote.api.find_record(token, zone, host.as_str()).await?;
        if !record.is_some_and(|r| r.is_proxied_cname_to(&target)) {
            return Err(DomainError::conflict(
                "app_addresses_adoption_dns",
                "the LarOS name must have a proxied CNAME to this tunnel before it can be adopted",
            )
            .with("host", host));
        }
        Ok(())
    }

    pub async fn apply(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        publication: NewPublication,
        snapshot: IngressSnapshot,
        progress: &mut AdoptionProgress,
    ) -> Result<(), DomainError> {
        let publication = self.publications.insert(publication).await?;
        progress.publication = Some(publication.id);
        // A timed-out PUT might still have succeeded. The adapter compares the
        // current rule to both versions before restoring the saved snapshot.
        let snapshot = progress.rewrite.insert(snapshot);
        self.remote
            .api
            .adopt_ingress(
                token,
                tunnel,
                &publication.hostname,
                snapshot,
                &self.remote.loopback(),
            )
            .await
    }

    pub async fn roll_back(&self, token: &ApiToken, tunnel: &TunnelToken, progress: AdoptionProgress) {
        if let Some(snapshot) = progress.rewrite
            && self
                .remote
                .api
                .restore_ingress(token, tunnel, &snapshot, &self.remote.loopback())
                .await
                .is_err()
        {
            tracing::error!("could not restore the adopted LarOS ingress rule");
        }
        if let Some(publication) = progress.publication
            && self.publications.delete(publication).await.is_err()
        {
            tracing::error!("could not undo the adopted LarOS publication");
        }
    }
}
