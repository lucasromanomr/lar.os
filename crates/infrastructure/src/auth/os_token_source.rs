use lar_domain::DomainError;
use lar_domain::auth::{SessionToken, TokenSource};

/// Session tokens from the operating system's secure random source.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsTokenSource;

impl TokenSource for OsTokenSource {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| DomainError::external("random source", e))?;
        Ok(SessionToken::from_bytes(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_differ() {
        let a = OsTokenSource.new_token().unwrap();
        let b = OsTokenSource.new_token().unwrap();
        assert_ne!(a, b);
    }
}
