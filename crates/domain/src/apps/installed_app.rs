use std::time::SystemTime;

use super::{AppId, AppSource};

/// An app the Lar manages: its record, not its containers.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledApp {
    pub id: AppId,
    pub name: String,
    /// Icon URL.
    pub icon: Option<String>,
    /// Host port of the web interface, when the app has one.
    pub web_port: Option<u16>,
    /// Path appended to the web port, `/` by default.
    pub web_path: String,
    pub source: AppSource,
    /// Version label shown to the user (the store version or the main image tag).
    pub version: Option<String>,
    pub installed_at: SystemTime,
}

/// An app described by its own Compose file instead of a store entry: what the
/// user pastes, or what a migration hands over. Installing it is slice 3.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomApp {
    pub id: AppId,
    pub name: String,
    pub icon: Option<String>,
    pub web_port: Option<u16>,
    pub web_path: String,
    /// The Compose YAML, written as given apart from the Lar's own substitutions.
    pub compose: String,
    pub source: AppSource,
}
