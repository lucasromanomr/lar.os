//! A Docker Compose file as the LarOS reads and rewrites it.
//!
//! The file is kept as a JSON value (YAML is parsed with `serde-saphyr`), so
//! keys the LarOS does not know survive untouched when it is written back.

mod data_mounts;
mod defaults;
mod env_vars;
mod fill_empty;
mod gpu;
mod image_tags;
mod overrides;
#[cfg(test)]
mod overrides_tests;
mod ports;
mod recipe_env;
mod relocate;
mod render;
mod settings;
#[cfg(test)]
mod settings_tests;
mod substitute;

use serde_json::{Map, Value};

pub use data_mounts::DataMount;
pub use defaults::{ServiceDefaults, ServiceNetwork};
pub use env_vars::{EnvNeed, EnvVar, GENERATED_SECRETS};
pub use ports::{PortProtocol, ServicePort};
pub use render::RenderSettings;

use super::ImageRef;
use crate::DomainError;

/// Largest compose file accepted, so a hostile file cannot exhaust memory.
const MAX_LEN: usize = 1024 * 1024;

/// A parsed Compose file with at least one service.
#[derive(Debug, Clone, PartialEq)]
pub struct ComposeFile(Value);

impl ComposeFile {
    pub fn parse(yaml: &str) -> Result<Self, DomainError> {
        if yaml.len() > MAX_LEN {
            return Err(DomainError::invalid(
                "compose_file_too_large",
                "the compose file is larger than 1 MiB",
            ));
        }
        let value: Value = serde_saphyr::from_str(yaml).map_err(|e| {
            DomainError::invalid("compose_file_broken", format!("the compose file is broken: {e}"))
                .with("detail", e)
        })?;
        let has_services = value
            .get("services")
            .and_then(Value::as_object)
            .is_some_and(|s| !s.is_empty() && s.values().all(Value::is_object));
        if !has_services {
            return Err(DomainError::invalid(
                "compose_no_services",
                "the compose file has no services",
            ));
        }
        Ok(Self(value))
    }

    /// The file as YAML, ready for `docker compose`.
    pub fn to_yaml(&self) -> Result<String, DomainError> {
        serde_saphyr::to_string(&self.0).map_err(|e| DomainError::Invalid(format!("compose file: {e}")))
    }

    /// The top-level `name:`, the project name the file asks for.
    pub fn project_name(&self) -> Option<String> {
        self.0.get("name").and_then(Value::as_str).map(str::to_owned)
    }

    /// Service names with their settings, in file order.
    pub fn services(&self) -> impl Iterator<Item = (&str, &Map<String, Value>)> {
        self.0
            .get("services")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(name, s)| Some((name.as_str(), s.as_object()?)))
    }

    /// A top-level section that maps names to settings (`volumes`, `configs`,
    /// `secrets`...), when the file has one.
    pub fn section(&self, key: &str) -> Option<&Map<String, Value>> {
        self.0.get(key).and_then(Value::as_object)
    }

    fn services_mut(&mut self) -> impl Iterator<Item = (&String, &mut Map<String, Value>)> {
        self.0
            .get_mut("services")
            .and_then(Value::as_object_mut)
            .into_iter()
            .flatten()
            .filter_map(|(name, s)| Some((name, s.as_object_mut()?)))
    }

    /// `(service, image)` for every service that names an image.
    pub fn images(&self) -> Vec<(String, ImageRef)> {
        self.services()
            .filter_map(|(name, s)| Some((name.to_owned(), ImageRef::parse(s.get("image")?.as_str()?))))
            .collect()
    }

    /// The platform a service explicitly requests, if any.
    pub fn platform(&self, service: &str) -> Option<&str> {
        self.0.get("services")?.get(service)?.get("platform")?.as_str()
    }

    /// Points `service` at another image; `false` when the service does not exist.
    pub fn set_image(&mut self, service: &str, image: &ImageRef) -> bool {
        match self.services_mut().find(|(name, _)| name.as_str() == service) {
            Some((_, s)) => {
                s.insert("image".into(), Value::String(image.to_string()));
                true
            }
            None => false,
        }
    }

    /// Every single host port the services publish.
    pub fn published_ports(&self) -> Vec<ServicePort> {
        self.services()
            .flat_map(|(name, s)| ports::published(name, s))
            .collect()
    }

    /// The tag of `service`'s image (or of the first image), used as the version label.
    pub fn version_of(&self, service: Option<&str>) -> Option<String> {
        let images = self.images();
        let pick = service
            .and_then(|s| images.iter().find(|(name, _)| name == s))
            .or_else(|| images.first());
        pick.map(|(_, image)| image.tag_or_latest().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "x-meta: &m {a: 1}\nservices:\n  web:\n    image: nginx:1.27\n    labels: *m\n  db:\n    image: postgres\n";

    #[test]
    fn parses_and_lists_images() {
        let f = ComposeFile::parse(FILE).unwrap();
        let images: Vec<String> = f.images().iter().map(|(s, i)| format!("{s}={i}")).collect();
        assert_eq!(images, ["web=nginx:1.27", "db=postgres"]);
        assert_eq!(f.version_of(Some("web")).as_deref(), Some("1.27"));
        assert_eq!(f.version_of(Some("db")).as_deref(), Some("latest"));
    }

    #[test]
    fn rejects_files_without_services() {
        for bad in [
            "",
            "services: {}",
            "services: [",
            "name: x",
            "services:\n  a: 1\n",
        ] {
            assert!(ComposeFile::parse(bad).is_err(), "{bad:?}");
        }
        assert!(ComposeFile::parse(&"#".repeat(MAX_LEN + 1)).is_err());
    }

    #[test]
    fn round_trips_through_yaml_and_swaps_images() {
        let mut f = ComposeFile::parse(FILE).unwrap();
        assert!(f.set_image("web", &ImageRef::parse("nginx:1.28")));
        assert!(!f.set_image("nope", &ImageRef::parse("x")));
        let again = ComposeFile::parse(&f.to_yaml().unwrap()).unwrap();
        assert_eq!(again, f);
        assert_eq!(again.version_of(None).as_deref(), Some("1.28"));
    }
}
