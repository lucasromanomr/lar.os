//! Resolve open URLs for the apps a member can already see.

use std::collections::{BTreeMap, BTreeSet};

use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::cloudflare::AppAddressState;
use lar_domain::gateway::Hostname;

use super::ResolveTunnelHost;

/// A public host and the framing policy associated with its route.
#[derive(Debug, PartialEq, Eq)]
pub struct PublicAppHost {
    /// The public hostname from the selected route.
    pub host: Hostname,
    /// Published apps keep their framing policy. Wildcard addresses allow only the chosen LarOS name.
    pub automatic_frame_allowed: Option<bool>,
}

/// Computes app open URLs using the gateway's local view.
#[derive(Debug, Clone)]
pub struct ListAppPublicHosts(ResolveTunnelHost);

impl ListAppPublicHosts {
    /// Shares the gateway resolver so permissions only filter the fully resolved names.
    pub fn new(resolver: ResolveTunnelHost) -> Self {
        Self(resolver)
    }

    /// Reads the LarOS address for an app the caller already authorized, for display only.
    pub async fn display_address(&self, id: &AppId) -> Result<Option<(Hostname, bool)>, DomainError> {
        let mut view = self.0.read_fresh_view().await?;
        Ok(view
            .directory
            .entries
            .remove(id)
            .and_then(|entry| Some((entry.hostname?, entry.state == AppAddressState::Published))))
    }

    /// Lists addresses for already visible apps when called from a published LarOS host.
    pub async fn execute(
        &self,
        source: &Hostname,
        visible_ids: &BTreeSet<&str>,
    ) -> Result<Option<BTreeMap<String, PublicAppHost>>, DomainError> {
        let view = self.0.cached_routing_view().await?;
        if !view
            .snapshot
            .publications
            .iter()
            .any(|p| p.route_id.is_none() && &p.hostname == source)
        {
            return Ok(None);
        }
        let frame = view
            .snapshot
            .settings
            .as_ref()
            .is_some_and(|s| s.scope.laros_name() == source);
        Ok(Some(
            view.directory
                .entries
                .iter()
                .filter_map(|(id, entry)| {
                    if !visible_ids.contains(id.as_str()) {
                        return None;
                    }
                    Some((
                        id.to_string(),
                        PublicAppHost {
                            host: entry.hostname.as_ref()?.clone(),
                            automatic_frame_allowed: (entry.state == AppAddressState::Active)
                                .then_some(frame),
                        },
                    ))
                })
                .collect(),
        ))
    }
}
