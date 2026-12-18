//! DTOs of the image tags, ports, variables, folders and labels the user adds to an app.

use lar_domain::apps::{
    AppOverrides, EnvOverride, ImageTagOverride, LabelOverride, PortOverride, PortProtocol, ServicePort,
    VolumeOverride,
};
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// Transport of a published port.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PortProtocolDto {
    Tcp,
    Udp,
}

/// A container port of `service` published on `hostPort`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PortOverrideDto {
    pub service: String,
    pub container_port: u16,
    pub protocol: PortProtocolDto,
    pub host_port: u16,
}

/// An environment variable of `service`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EnvOverrideDto {
    pub service: String,
    pub name: String,
    pub value: String,
}

/// A host folder mounted into `service`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VolumeOverrideDto {
    pub service: String,
    pub host_path: String,
    pub container_path: String,
    pub read_only: bool,
}

/// A literal tag for the existing image repository of one service.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ImageTagOverrideDto {
    pub service: String,
    pub tag: String,
}

impl From<ImageTagOverrideDto> for ImageTagOverride {
    fn from(item: ImageTagOverrideDto) -> Self {
        Self {
            service: item.service,
            tag: item.tag,
        }
    }
}

/// A label on `service`'s containers.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LabelOverrideDto {
    pub service: String,
    pub key: String,
    pub value: String,
}

/// A nullable patch field: left out keeps the value, `null` clears it.
#[derive(Debug, Default)]
pub enum Change {
    #[default]
    Keep,
    Set(Option<String>),
}

impl<'de> Deserialize<'de> for Change {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Option::<String>::deserialize(d).map(Self::Set)
    }
}

impl Change {
    /// The value after the patch.
    pub fn apply(self, current: Option<String>) -> Option<String> {
        match self {
            Self::Keep => current,
            Self::Set(value) => value,
        }
    }
}

impl From<PortProtocol> for PortProtocolDto {
    fn from(p: PortProtocol) -> Self {
        match p {
            PortProtocol::Tcp => Self::Tcp,
            PortProtocol::Udp => Self::Udp,
        }
    }
}

impl From<PortProtocolDto> for PortProtocol {
    fn from(p: PortProtocolDto) -> Self {
        match p {
            PortProtocolDto::Tcp => Self::Tcp,
            PortProtocolDto::Udp => Self::Udp,
        }
    }
}

impl From<ServicePort> for PortOverrideDto {
    fn from(p: ServicePort) -> Self {
        Self {
            service: p.service,
            container_port: p.target,
            protocol: p.protocol.into(),
            host_port: p.published,
        }
    }
}

impl From<PortOverride> for PortOverrideDto {
    fn from(p: PortOverride) -> Self {
        Self {
            service: p.service,
            container_port: p.container_port,
            protocol: p.protocol.into(),
            host_port: p.host_port,
        }
    }
}

impl From<PortOverrideDto> for PortOverride {
    fn from(p: PortOverrideDto) -> Self {
        Self {
            service: p.service,
            container_port: p.container_port,
            protocol: p.protocol.into(),
            host_port: p.host_port,
        }
    }
}

/// The override lists, as the settings DTO carries them.
pub type OverrideLists = (
    Vec<PortOverrideDto>,
    Vec<EnvOverrideDto>,
    Vec<VolumeOverrideDto>,
    Vec<LabelOverrideDto>,
    Vec<ImageTagOverrideDto>,
);

/// Splits the domain overrides into the DTO lists.
pub fn lists(o: AppOverrides) -> OverrideLists {
    (
        o.ports.into_iter().map(Into::into).collect(),
        o.env
            .into_iter()
            .map(|e| EnvOverrideDto {
                service: e.service,
                name: e.name,
                value: e.value,
            })
            .collect(),
        o.volumes
            .into_iter()
            .map(|v| VolumeOverrideDto {
                service: v.service,
                host_path: v.host_path,
                container_path: v.container_path,
                read_only: v.read_only,
            })
            .collect(),
        o.labels
            .into_iter()
            .map(|l| LabelOverrideDto {
                service: l.service,
                key: l.key,
                value: l.value,
            })
            .collect(),
        o.image_tags
            .into_iter()
            .map(|item| ImageTagOverrideDto {
                service: item.service,
                tag: item.tag,
            })
            .collect(),
    )
}

impl From<EnvOverrideDto> for EnvOverride {
    fn from(e: EnvOverrideDto) -> Self {
        Self {
            service: e.service,
            name: e.name,
            value: e.value,
        }
    }
}

impl From<VolumeOverrideDto> for VolumeOverride {
    fn from(v: VolumeOverrideDto) -> Self {
        Self {
            service: v.service,
            host_path: v.host_path,
            container_path: v.container_path,
            read_only: v.read_only,
        }
    }
}

impl From<LabelOverrideDto> for LabelOverride {
    fn from(l: LabelOverrideDto) -> Self {
        Self {
            service: l.service,
            key: l.key,
            value: l.value,
        }
    }
}
