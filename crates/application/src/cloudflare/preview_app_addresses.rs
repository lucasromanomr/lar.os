//! Compute setup examples locally with the same scope as activation.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::cloudflare::{PublicationStore, app_addresses};
use lar_domain::gateway::{Hostname, RouteRepository};

use super::plan_app_address_activation::setup_scope;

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
    apps: Arc<dyn AppRepository>,
    routes: Arc<dyn RouteRepository>,
    publications: Arc<dyn PublicationStore>,
    laros_port: u16,
}

impl PreviewAppAddresses {
    /// Reads the same local app and routing records used to assign automatic addresses.
    pub fn new(
        apps: Arc<dyn AppRepository>,
        routes: Arc<dyn RouteRepository>,
        publications: Arc<dyn PublicationStore>,
        laros_port: u16,
    ) -> Self {
        Self {
            apps,
            routes,
            publications,
            laros_port,
        }
    }

    /// Uses up to three installed apps, filling in with neutral examples when needed.
    pub async fn execute(
        &self,
        name: Hostname,
        zone: Hostname,
    ) -> Result<Vec<AppAddressExample>, DomainError> {
        let scope = setup_scope(name, zone)?;
        let apps = self.apps.list().await?;
        let mut examples = app_addresses(
            &scope,
            &apps,
            &self.routes.list().await?,
            &self.publications.list().await?,
            self.laros_port,
        )?
        .into_values()
        .filter(|address| &address.hostname != scope.laros_name())
        .take(3)
        .map(|address| AppAddressExample {
            hostname: address.hostname,
            app_id: address.app_id.to_string(),
            sample: false,
        })
        .collect::<Vec<_>>();
        let target = if examples.is_empty() { 3 } else { 2 };
        for id in ["notes", "photos", "music"] {
            if examples.len() >= target {
                break;
            }
            if !examples.iter().any(|example| example.app_id == id) {
                examples.push(AppAddressExample {
                    hostname: scope.app_hostname(id)?,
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
