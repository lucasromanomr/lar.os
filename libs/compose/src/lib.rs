//! Docker Compose files from `docker run` commands and simple forms.
//!
//! The output is always one service, written as YAML that `docker compose`
//! accepts. See the README for the supported options.
#![warn(missing_docs)]

mod docker_run;
mod error;
mod flags;
mod form;
mod service;
mod words;

pub use docker_run::from_docker_run;
pub use error::{ConvertError, ValueKind};
/// Runs the README example as a test.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;

pub use form::{Form, FormPort, FormVolume, from_form};

/// A Compose file built from another description of an app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// The Compose file, as YAML.
    pub yaml: String,
    /// A name for the app taken from the input (`--name` or the image), if any.
    pub name: Option<String>,
    /// Things the user should know: dropped options, values to check.
    pub warnings: Vec<String>,
}
