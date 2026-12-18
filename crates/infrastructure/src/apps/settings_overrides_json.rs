//! The `overrides` column of `apps_settings`: the user's ports, variables,
//! folders, labels and image tags as JSON. Private to [`super::SqliteAppSettings`].

use lar_domain::DomainError;
use lar_domain::apps::{
    AppOverrides, EnvOverride, ImageTagOverride, LabelOverride, PortOverride, PortProtocol, VolumeOverride,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    #[serde(default)]
    ports: Vec<(String, u16, bool, u16)>,
    #[serde(default)]
    env: Vec<(String, String, String)>,
    #[serde(default)]
    volumes: Vec<(String, String, String, bool)>,
    #[serde(default)]
    labels: Vec<(String, String, String)>,
    #[serde(default)]
    image_tags: Vec<(String, String)>,
}

/// JSON for the column; ports are `[service, container, udp, host]`.
pub(super) fn to_json(o: &AppOverrides) -> Result<String, DomainError> {
    let stored = Stored {
        image_tags: o
            .image_tags
            .iter()
            .map(|i| (i.service.clone(), i.tag.clone()))
            .collect(),
        ports: o
            .ports
            .iter()
            .map(|p| {
                (
                    p.service.clone(),
                    p.container_port,
                    p.protocol == PortProtocol::Udp,
                    p.host_port,
                )
            })
            .collect(),
        env: o
            .env
            .iter()
            .map(|e| (e.service.clone(), e.name.clone(), e.value.clone()))
            .collect(),
        volumes: o
            .volumes
            .iter()
            .map(|v| {
                (
                    v.service.clone(),
                    v.host_path.clone(),
                    v.container_path.clone(),
                    v.read_only,
                )
            })
            .collect(),
        labels: o
            .labels
            .iter()
            .map(|l| (l.service.clone(), l.key.clone(), l.value.clone()))
            .collect(),
    };
    serde_json::to_string(&stored).map_err(|e| DomainError::external("app settings", e))
}

/// Reads the column back.
pub(super) fn from_json(text: &str) -> Result<AppOverrides, DomainError> {
    let s: Stored =
        serde_json::from_str(text).map_err(|_| DomainError::external("stored app settings", "overrides"))?;
    Ok(AppOverrides {
        image_tags: s
            .image_tags
            .into_iter()
            .map(|(service, tag)| ImageTagOverride { service, tag })
            .collect(),
        ports: s
            .ports
            .into_iter()
            .map(|(service, container_port, udp, host_port)| PortOverride {
                service,
                container_port,
                protocol: if udp { PortProtocol::Udp } else { PortProtocol::Tcp },
                host_port,
            })
            .collect(),
        env: s
            .env
            .into_iter()
            .map(|(service, name, value)| EnvOverride { service, name, value })
            .collect(),
        volumes: s
            .volumes
            .into_iter()
            .map(|(service, host_path, container_path, read_only)| VolumeOverride {
                service,
                host_path,
                container_path,
                read_only,
            })
            .collect(),
        labels: s
            .labels
            .into_iter()
            .map(|(service, key, value)| LabelOverride { service, key, value })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_saved_before_image_tags_keep_their_overrides() {
        let settings = super::from_json(r#"{"ports":[["web",80,false,8080]]}"#).unwrap();
        assert_eq!(settings.ports[0].host_port, 8080);
        assert!(settings.image_tags.is_empty());
    }
}
