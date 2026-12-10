use thiserror::Error;

/// Errors in domain words. Adapters map their own errors into these; the API
/// layer maps these to HTTP in one place (`lar-api/src/error.rs`).
#[derive(Debug, Error)]
pub enum DomainError {
    /// Input broke a rule. The message is shown to the user.
    #[error("{0}")]
    Invalid(String),
    #[error("{0} not found")]
    NotFound(String),
    /// The action clashes with the current state (already exists, in use).
    #[error("{0}")]
    Conflict(String),
    #[error("sign in required")]
    Unauthorized,
    #[error("not allowed")]
    Forbidden,
    /// Too many attempts in a short time; the client must wait.
    #[error("too many attempts, try again later")]
    RateLimited,
    /// The action changes the whole machine, and LarOS runs in trial mode
    /// (`LAR_TRIAL`) next to Home io, which shares that machine.
    #[error("disabled in trial mode while Home io runs on this machine")]
    TrialMode,
    #[error("{0} is not available on this machine")]
    Unavailable(&'static str),
    #[error("could not read {what}: {reason}")]
    Read { what: &'static str, reason: String },
    /// An outside system failed (database, Docker, disk). Logged, shown generically.
    #[error("{what} failed: {reason}")]
    External { what: &'static str, reason: String },
}

impl DomainError {
    pub fn external(what: &'static str, err: impl std::fmt::Display) -> Self {
        Self::External {
            what,
            reason: err.to_string(),
        }
    }
}
