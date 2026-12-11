use crate::DomainError;

/// The password that protects an exported file. It is chosen for the file, not an account's.
#[derive(Clone, PartialEq, Eq)]
pub struct TransferPassword(String);

/// Shortest password accepted: the file holds every account and token of the server.
const MIN_CHARS: usize = 8;
const MAX_CHARS: usize = 1024;

impl TransferPassword {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let n = raw.chars().count();
        if !(MIN_CHARS..=MAX_CHARS).contains(&n) {
            return Err(DomainError::invalid(
                "settings_transfer_password_short",
                "the password needs at least 8 characters",
            )
            .with("min", MIN_CHARS));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for TransferPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TransferPassword(…)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_eight_characters() {
        assert_eq!(
            TransferPassword::parse("short").unwrap_err().code(),
            Some("settings_transfer_password_short")
        );
        assert_eq!(TransferPassword::parse("ãããããããã").unwrap().expose(), "ãããããããã");
        assert!(!format!("{:?}", TransferPassword::parse("very secret").unwrap()).contains("secret"));
    }
}
