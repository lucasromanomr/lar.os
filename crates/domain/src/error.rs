use thiserror::Error;

/// Errors a port can report, in domain words. Adapters map their own errors into these.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("{0} is not available on this machine")]
    Unavailable(&'static str),
    #[error("could not read {what}: {reason}")]
    Read { what: &'static str, reason: String },
}
