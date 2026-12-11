use crate::DomainError;

/// What a token may do, on top of what its owner's role allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiTokenScope {
    /// Only reads: `GET` and `HEAD`.
    Read,
    /// Reads and changes, like the owner in the browser (minus the account itself).
    Act,
}

impl ApiTokenScope {
    /// The stored and wire form.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Act => "act",
        }
    }

    /// Reads the stored form.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "read" => Ok(Self::Read),
            "act" => Ok(Self::Act),
            other => Err(DomainError::Invalid(format!("unknown token scope {other:?}"))),
        }
    }

    /// Whether a request that changes something (`writes`) fits the scope.
    pub fn allows(self, writes: bool) -> bool {
        !writes || self == Self::Act
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_tokens_only_read() {
        assert!(ApiTokenScope::Read.allows(false));
        assert!(!ApiTokenScope::Read.allows(true));
        assert!(ApiTokenScope::Act.allows(true));
    }

    #[test]
    fn round_trips_its_stored_form() {
        for scope in [ApiTokenScope::Read, ApiTokenScope::Act] {
            assert_eq!(ApiTokenScope::parse(scope.as_str()).unwrap(), scope);
        }
        assert!(ApiTokenScope::parse("admin").is_err());
    }
}
