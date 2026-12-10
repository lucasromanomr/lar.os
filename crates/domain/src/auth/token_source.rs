use super::SessionToken;
use crate::DomainError;

/// Port: fresh, unpredictable session tokens.
pub trait TokenSource: Send + Sync {
    fn new_token(&self) -> Result<SessionToken, DomainError>;
}
