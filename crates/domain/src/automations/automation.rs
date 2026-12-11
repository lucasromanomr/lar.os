use crate::DomainError;

use super::{Action, Trigger};

/// The name the owner gives an automation: 1 to 64 characters, no control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationName(String);

impl AutomationName {
    pub fn new(raw: &str) -> Result<Self, DomainError> {
        let s = raw.trim();
        if s.is_empty() || s.chars().count() > 64 || s.chars().any(char::is_control) {
            return Err(DomainError::invalid(
                "automation_name_invalid",
                "a name has 1 to 64 characters",
            ));
        }
        Ok(Self(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An automation to create.
#[derive(Debug, Clone, PartialEq)]
pub struct NewAutomation {
    pub name: AutomationName,
    pub trigger: Trigger,
    pub action: Action,
}

/// How the last run went.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// Unix seconds.
    pub at: i64,
    /// `None` when it worked; else a short English reason for the log and the list.
    pub error: Option<String>,
}

/// A stored automation.
#[derive(Debug, Clone, PartialEq)]
pub struct Automation {
    pub id: i64,
    pub name: AutomationName,
    pub trigger: Trigger,
    pub action: Action,
    pub enabled: bool,
    pub last: Option<Outcome>,
}

/// A change to an automation; `None` keeps the field.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutomationPatch {
    pub name: Option<AutomationName>,
    pub enabled: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_bounded() {
        assert_eq!(AutomationName::new("  Nightly  ").unwrap().as_str(), "Nightly");
        assert!(AutomationName::new(" ").is_err());
        assert!(AutomationName::new(&"x".repeat(65)).is_err());
    }
}
