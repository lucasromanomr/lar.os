//! Compute setup examples locally with the same scope as activation.

use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::cloudflare::app_address_directory;
use lar_domain::gateway::Hostname;

use super::{ResolveTunnelHost, plan_app_address_activation::setup_scope};

/// One example shown before confirming setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressExample {
    /// The installed or neutral example app ID.
    pub app_id: String,
    /// The address generated from the candidate LarOS name.
    pub hostname: Hostname,
    /// Whether the ID is an example rather than an installed app.
    pub sample: bool,
}

/// Computes a small preview without accessing Cloudflare.
#[derive(Clone)]
pub struct PreviewAppAddresses {
    resolver: ResolveTunnelHost,
    laros_port: u16,
}

impl PreviewAppAddresses {
    /// Reads the same local app and routing records used to assign automatic addresses.
    pub fn new(resolver: ResolveTunnelHost, laros_port: u16) -> Self {
        Self { resolver, laros_port }
    }

    /// Uses up to three installed apps, filling in with neutral examples when needed.
    pub async fn execute(
        &self,
        name: Hostname,
        zone: Hostname,
    ) -> Result<Vec<AppAddressExample>, DomainError> {
        let scope = setup_scope(name, zone)?;
        let view = self.resolver.read_fresh_view().await?;
        let data = view.snapshot;
        let directory = app_address_directory(
            Some(&scope),
            &data.apps,
            &data.routes,
            &data.publications,
            &data.names,
            self.laros_port,
        )?;
        let mut examples = directory
            .hosts
            .values()
            .filter(|address| &address.hostname != scope.laros_name())
            .take(3)
            .map(|address| AppAddressExample {
                hostname: address.hostname.clone(),
                app_id: address.app_id.to_string(),
                sample: false,
            })
            .collect::<Vec<_>>();
        let target = if examples.is_empty() { 3 } else { 2 };
        for id in ["notes", "photos", "music"] {
            if examples.len() >= target {
                break;
            }
            let sample = scope.app_hostname(id)?;
            let sample_id = AppId::parse(id)?;
            if !directory.entries.contains_key(&sample_id)
                && !directory.reserved_by_other(&sample, &sample_id)
                && &sample != scope.laros_name()
                && !data.routes.iter().any(|r| r.hostname == sample)
                && !data.publications.iter().any(|p| p.hostname == sample)
            {
                examples.push(AppAddressExample {
                    hostname: sample,
                    app_id: id.into(),
                    sample: true,
                });
            }
        }
        Ok(examples)
    }
}

impl std::fmt::Debug for PreviewAppAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewAppAddresses").finish_non_exhaustive()
    }
}
