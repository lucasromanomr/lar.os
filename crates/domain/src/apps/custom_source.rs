//! Where a custom app's Compose file comes from, and the port that turns
//! the other sources (a link, a `docker run` command, a form) into one.

use async_trait::async_trait;

use super::ComposeUrl;
use crate::DomainError;

/// What the user gives to describe a custom app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomSource {
    /// A Compose file, pasted as is.
    Compose(String),
    /// A link to a Compose file.
    Url(ComposeUrl),
    /// A `docker run ...` command.
    DockerRun(String),
    /// A filled-in form.
    Form(AppForm),
}

/// A form for one container: what most single-image apps need.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppForm {
    /// Service name; taken from the image when empty.
    pub name: String,
    /// Image reference, such as `nginx:1.27`.
    pub image: String,
    /// Published ports.
    pub ports: Vec<FormPort>,
    /// Folders and volumes.
    pub volumes: Vec<FormVolume>,
    /// Environment variables, in order.
    pub env: Vec<(String, String)>,
    /// Restart policy name.
    pub restart: Option<String>,
    /// Memory limit in MiB.
    pub memory_mib: Option<u32>,
}

/// A host port published to a container port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormPort {
    /// Port on the host.
    pub host: u16,
    /// Port in the container.
    pub container: u16,
    /// UDP instead of TCP.
    pub udp: bool,
}

/// A host folder or named volume mounted in the container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormVolume {
    /// Absolute host path or volume name.
    pub host: String,
    /// Absolute path in the container.
    pub container: String,
    /// Mount read only.
    pub read_only: bool,
}

/// A Compose file made from another source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedCompose {
    /// The Compose YAML.
    pub compose: String,
    /// A name for the app found in the source, if any.
    pub name: Option<String>,
    /// What the user should check before installing.
    pub warnings: Vec<String>,
}

/// Port: turns a custom source into a Compose file. Fetching a link is network
/// I/O; the conversions live in a library the domain does not depend on.
#[async_trait]
pub trait ComposeSources: Send + Sync {
    /// Downloads a Compose file. Only public `https` hosts, a small size and a
    /// short time are allowed: the server runs as root inside the home network.
    async fn fetch(&self, url: &ComposeUrl) -> Result<String, DomainError>;
    /// Converts a `docker run` command; unknown options are an `Invalid` error naming them.
    fn convert_docker_run(&self, command: &str) -> Result<ConvertedCompose, DomainError>;
    /// Builds the Compose file for a form.
    fn convert_form(&self, form: &AppForm) -> Result<ConvertedCompose, DomainError>;
}
