//! Local naming preferences and the transaction boundary for reading and changing them.

use std::collections::BTreeMap;

use async_trait::async_trait;

use super::{
    AppAddressDirectory, AppAddressLabel, AppAddressSettings, Publication, app_address_directory,
    app_http_port,
};
use crate::DomainError;
use crate::apps::{AppId, InstalledApp};
use crate::gateway::{Hostname, Route};

/// Saved settings for one app. An absent row means automatic and enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressPreference {
    /// The saved label, preserved even when a scope change makes it invalid.
    pub label: Option<String>,
    /// Whether LarOS serves this app through the wildcard.
    pub enabled: bool,
}

impl Default for AppAddressPreference {
    fn default() -> Self {
        Self {
            label: None,
            enabled: true,
        }
    }
}

/// The inputs to a directory, all read at the same revision.
#[derive(Debug, Default)]
pub struct AppAddressSnapshot {
    /// Changes with routing inputs and invalidates pending gate tickets.
    pub revision: i64,
    /// The active wildcard, when enabled.
    pub settings: Option<AppAddressSettings>,
    /// All installed apps, including those hidden from a member.
    pub apps: Vec<InstalledApp>,
    /// Enabled and disabled route reservations.
    pub routes: Vec<Route>,
    /// Explicit publications in oldest-first order.
    pub publications: Vec<Publication>,
    /// Non-default per-app preferences.
    pub names: BTreeMap<AppId, AppAddressPreference>,
}

impl AppAddressSnapshot {
    /// Resolves the active directory from this snapshot.
    pub fn directory(&self, laros_port: u16) -> Result<AppAddressDirectory, DomainError> {
        app_address_directory(
            self.settings.as_ref().map(|s| &s.scope),
            &self.apps,
            &self.routes,
            &self.publications,
            &self.names,
            laros_port,
        )
    }

    /// Checks a mutation against current scope, name reservations and the installed HTTP origin.
    pub fn validate(
        &self,
        app: &AppId,
        change: &AppAddressChange,
        laros_port: u16,
    ) -> Result<Option<Hostname>, DomainError> {
        let settings = self
            .settings
            .as_ref()
            .ok_or_else(|| DomainError::invalid("app_address_feature_off", "turn on app addresses first"))?;
        let candidate = match change {
            AppAddressChange::Label(Some(raw)) => {
                Some(AppAddressLabel::parse(raw, &settings.scope)?.hostname(&settings.scope)?)
            }
            _ => None,
        };
        let installed = self
            .apps
            .iter()
            .find(|row| &row.id == app)
            .ok_or_else(|| DomainError::NotFound("app".into()))?;
        if app_http_port(installed, laros_port).is_none() {
            return Err(DomainError::invalid(
                "app_address_no_http_page",
                "the app has no HTTP page",
            ));
        }
        if let Some(host) = &candidate
            && (self.directory(laros_port)?.reserved_by_other(host, app)
                || self.routes.iter().any(|route| &route.hostname == host)
                || self.publications.iter().any(|p| &p.hostname == host))
        {
            return Err(address_taken());
        }
        Ok(candidate)
    }
}

/// One independent change to the preference.
#[derive(Debug, Clone)]
pub enum AppAddressChange {
    /// Save a custom label or revert to the automatic name.
    Label(Option<String>),
    /// Turn the wildcard address on or off.
    Enabled(bool),
}

impl AppAddressChange {
    /// Updates the selected field and keeps the previous value of the other field.
    pub fn apply(&self, previous: &AppAddressPreference) -> AppAddressPreference {
        match self {
            Self::Label(label) => AppAddressPreference {
                label: label.as_ref().map(|label| label.to_ascii_lowercase()),
                ..previous.clone()
            },
            Self::Enabled(enabled) => AppAddressPreference {
                enabled: *enabled,
                ..previous.clone()
            },
        }
    }
}

/// The same private error is used for local checks and the unique database index.
pub fn address_taken() -> DomainError {
    DomainError::conflict(
        "app_address_taken",
        "another app or route already uses this address",
    )
}

/// Reads the routing inputs together and revalidates edits inside the write transaction.
#[async_trait]
pub trait AppAddressNames: Send + Sync {
    /// Reads the current committed routing revision without loading directory inputs.
    async fn revision(&self) -> Result<i64, DomainError>;

    /// Reads one consistent directory snapshot.
    async fn snapshot(&self) -> Result<AppAddressSnapshot, DomainError>;

    /// Applies a locally valid change after confirming the remotely checked scope is still current.
    async fn change(
        &self,
        app: &AppId,
        change: &AppAddressChange,
        expected: Option<&AppAddressSettings>,
        laros_port: u16,
    ) -> Result<(), DomainError>;
}
