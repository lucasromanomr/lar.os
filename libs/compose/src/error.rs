//! Why a conversion failed.

use thiserror::Error;

/// A reason the input could not become a Compose file. Messages are shown to users.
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
    /// A flag that needs a value came last.
    #[error("{0} needs a value")]
    MissingValue(String),
    /// Flags this crate does not know, all of them.
    #[error("unsupported options: {}", .0.join(", "))]
    UnknownFlags(Vec<String>),
    /// A value that cannot be used, with the reason.
    #[error("{0}")]
    Invalid(String),
}
