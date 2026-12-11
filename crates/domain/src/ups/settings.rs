use crate::DomainError;

/// What LarOS does when the power fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpsSettings {
    /// Power the server off on battery before it runs out.
    pub shutdown: bool,
    /// Charge at or below which the server powers off; the UPS's own low-battery signal also counts.
    pub shutdown_at: u8,
}

impl Default for UpsSettings {
    /// A clean shutdown at 30 % leaves room for an old battery that drops fast.
    fn default() -> Self {
        Self {
            shutdown: true,
            shutdown_at: 30,
        }
    }
}

impl UpsSettings {
    pub fn new(shutdown: bool, shutdown_at: u8) -> Result<Self, DomainError> {
        if !(10..=90).contains(&shutdown_at) {
            return Err(
                DomainError::invalid("ups_threshold_invalid", "choose between 10 and 90 %")
                    .with("min", 10)
                    .with("max", 90),
            );
        }
        Ok(Self {
            shutdown,
            shutdown_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_between_10_and_90() {
        assert!(UpsSettings::new(true, 10).is_ok());
        assert_eq!(
            UpsSettings::new(true, 95).unwrap_err().code(),
            Some("ups_threshold_invalid")
        );
    }
}
