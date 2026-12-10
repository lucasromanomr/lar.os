use crate::DomainError;

/// What the server can be told to do with its own power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerAction {
    /// Reboot the machine.
    Restart,
    /// Power the machine off.
    Shutdown,
}

impl PowerAction {
    /// Parses the wire word: `restart` or `shutdown`.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "restart" => Ok(Self::Restart),
            "shutdown" => Ok(Self::Shutdown),
            _ => Err(DomainError::Invalid(format!(
                "{raw:?} is not a power action (restart or shutdown)"
            ))),
        }
    }

    /// The wire word for this action.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Restart => "restart",
            Self::Shutdown => "shutdown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_the_wire_words() {
        for a in [PowerAction::Restart, PowerAction::Shutdown] {
            assert_eq!(PowerAction::parse(a.as_str()).ok(), Some(a));
        }
        assert!(PowerAction::parse("reboot").is_err());
        assert!(PowerAction::parse("").is_err());
    }
}
