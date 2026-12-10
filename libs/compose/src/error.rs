//! Why a conversion failed.

use thiserror::Error;

/// A reason the input could not become a Compose file. The messages are
/// English; callers that show them to people word each variant themselves.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConvertError {
    /// Nothing to convert.
    #[error("the command is empty")]
    Empty,
    /// The text is not a `docker run` command.
    #[error("this is not a `docker run` command")]
    NotDockerRun,
    /// A quote was opened and never closed.
    #[error("a quote is not closed")]
    UnclosedQuote,
    /// No image was given.
    #[error("the image is missing")]
    MissingImage,
    /// A flag (or a part of one) that needs a value has none.
    #[error("{0} needs a value")]
    MissingValue(String),
    /// Flags this crate does not know, all of them.
    #[error("unsupported options: {}", .0.join(", "))]
    UnknownFlags(Vec<String>),
    /// A known option used in a way Compose cannot express, as written.
    #[error("{0} is not supported")]
    Unsupported(String),
    /// A value that cannot be used for `what`.
    #[error("{value} is not a valid {}", what.noun())]
    BadValue {
        /// What the value was meant to be.
        what: ValueKind,
        /// The value as given.
        value: String,
    },
    /// A port number of 0.
    #[error("ports must be between 1 and 65535")]
    PortRange,
    /// A memory limit under the smallest Docker accepts.
    #[error("the memory limit must be at least {} MiB", crate::form::MIN_MEMORY_MIB)]
    MemoryTooLow,
    /// The YAML writer failed.
    #[error("could not write the compose file: {0}")]
    Write(String),
}

/// What a [`ConvertError::BadValue`] was meant to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// An image reference.
    Image,
    /// A container or app name.
    Name,
    /// A `-p` port mapping.
    Port,
    /// An environment variable name or `KEY=value`.
    EnvVar,
    /// A restart policy.
    RestartPolicy,
    /// A named volume.
    VolumeName,
    /// A size such as `512m`, with its flag.
    Size,
    /// A host folder or volume name.
    HostPath,
    /// An absolute path inside the container.
    ContainerPath,
}

impl ValueKind {
    /// The English noun used in messages.
    pub fn noun(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Name => "name",
            Self::Port => "port",
            Self::EnvVar => "environment variable",
            Self::RestartPolicy => "restart policy",
            Self::VolumeName => "volume name",
            Self::Size => "size",
            Self::HostPath => "host path",
            Self::ContainerPath => "container path",
        }
    }
}
