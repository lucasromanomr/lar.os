use lar_domain::apps::{AppForm, FormPort, FormVolume};
use serde::Deserialize;
use ts_rs::TS;

/// A one-container app described field by field.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppFormDto {
    /// Service name; taken from the image when empty.
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
    pub image: String,
    #[serde(default)]
    pub ports: Vec<FormPortDto>,
    #[serde(default)]
    pub volumes: Vec<FormVolumeDto>,
    #[serde(default)]
    pub env: Vec<EnvVarDto>,
    /// `no`, `always`, `unless-stopped` or `on-failure`.
    #[serde(default)]
    #[ts(optional)]
    pub restart: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub memory_mib: Option<u32>,
}

/// A host port published to a container port.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FormPortDto {
    pub host: u16,
    pub container: u16,
    #[serde(default)]
    #[ts(optional)]
    pub udp: Option<bool>,
}

/// A host folder or named volume mounted in the container.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FormVolumeDto {
    pub host: String,
    pub container: String,
    #[serde(default)]
    #[ts(optional)]
    pub read_only: Option<bool>,
}

/// One environment variable.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnvVarDto {
    pub name: String,
    pub value: String,
}

impl From<AppFormDto> for AppForm {
    fn from(f: AppFormDto) -> Self {
        Self {
            name: f.name.unwrap_or_default(),
            image: f.image,
            ports: f
                .ports
                .into_iter()
                .map(|p| FormPort {
                    host: p.host,
                    container: p.container,
                    udp: p.udp.unwrap_or(false),
                })
                .collect(),
            volumes: f
                .volumes
                .into_iter()
                .map(|v| FormVolume {
                    host: v.host,
                    container: v.container,
                    read_only: v.read_only.unwrap_or(false),
                })
                .collect(),
            env: f.env.into_iter().map(|e| (e.name, e.value)).collect(),
            restart: f.restart.filter(|r| !r.is_empty()),
            memory_mib: f.memory_mib,
        }
    }
}
