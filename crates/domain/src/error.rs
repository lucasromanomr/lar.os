use thiserror::Error;

/// Errors in domain words. Adapters map their own errors into these; the API
/// layer maps these to HTTP in one place (`lar-api/src/error.rs`).
#[derive(Debug, Error)]
pub enum DomainError {
    /// Input broke a rule. The UI shows only the generic `invalid` wording;
    /// for a rule people can fix, use [`DomainError::invalid`] instead.
    #[error("{0}")]
    Invalid(String),
    #[error("{0} not found")]
    NotFound(String),
    /// The action clashes with the current state (already exists, in use).
    #[error("{0}")]
    Conflict(String),
    /// A named rule was broken. `code` (snake_case, stable) lets the UI word it
    /// in the user's language, filling in `params`; `message` is the English
    /// text for logs and developers. Build it with [`DomainError::invalid`] or
    /// [`DomainError::conflict`] and add params with [`DomainError::with`].
    #[error("{message}")]
    Rule {
        code: &'static str,
        kind: RuleKind,
        message: String,
        params: Vec<(&'static str, String)>,
    },
    #[error("sign in required")]
    Unauthorized,
    #[error("not allowed")]
    Forbidden,
    /// Too many attempts in a short time; the client must wait.
    #[error("too many attempts, try again later")]
    RateLimited,
    /// The action changes the whole machine, and LarOS runs in trial mode
    /// (`LAR_TRIAL`) next to the previous installation, which shares that machine.
    #[error("disabled in trial mode to protect the existing installation")]
    TrialMode,
    #[error("{0} is not available on this machine")]
    Unavailable(&'static str),
    #[error("could not read {what}: {reason}")]
    Read { what: &'static str, reason: String },
    /// An outside system failed (database, Docker, disk). Logged, shown generically.
    #[error("{what} failed: {reason}")]
    External { what: &'static str, reason: String },
}

/// What a broken [`DomainError::Rule`] means for the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// The input itself is wrong (HTTP 400).
    Invalid,
    /// The input is fine but clashes with the current state (HTTP 409).
    Conflict,
    /// A service the action needs is off or cannot be reached (HTTP 503).
    Unavailable,
    /// The caller may not do this, for a reason it can show (HTTP 403).
    Forbidden,
    /// The caller must wait before trying again (HTTP 429).
    RateLimited,
}

impl DomainError {
    /// Input broke the rule `code`; `message` is the English text for logs.
    pub fn invalid(code: &'static str, message: impl Into<String>) -> Self {
        Self::rule(code, RuleKind::Invalid, message.into())
    }

    /// The action clashes with the current state, by the rule `code`.
    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::rule(code, RuleKind::Conflict, message.into())
    }

    /// A service the action needs is off or out of reach, by the rule `code`
    /// (an outside service down, a feature turned off by configuration).
    pub fn unavailable_rule(code: &'static str, message: impl Into<String>) -> Self {
        Self::rule(code, RuleKind::Unavailable, message.into())
    }

    /// The caller may not do this, by the rule `code` (a read-only token trying to change
    /// something). Plain [`DomainError::Forbidden`] stays for "not yours, no details".
    pub fn forbidden_rule(code: &'static str, message: impl Into<String>) -> Self {
        Self::rule(code, RuleKind::Forbidden, message.into())
    }

    /// Requests are temporarily limited, by the rule `code`.
    pub fn rate_limited_rule(code: &'static str, message: impl Into<String>) -> Self {
        Self::rule(code, RuleKind::RateLimited, message.into())
    }

    /// The value of a rule parameter, when present.
    pub fn param(&self, name: &str) -> Option<&str> {
        match self {
            Self::Rule { params, .. } => params
                .iter()
                .find_map(|(key, value)| (*key == name).then_some(value.as_str())),
            _ => None,
        }
    }

    fn rule(code: &'static str, kind: RuleKind, message: String) -> Self {
        Self::Rule {
            code,
            kind,
            message,
            params: Vec::new(),
        }
    }

    /// Adds a value the translated text shows (a port, a name, a limit).
    /// Other variants have no params and come back unchanged.
    pub fn with(mut self, name: &'static str, value: impl ToString) -> Self {
        if let Self::Rule { params, .. } = &mut self {
            params.push((name, value.to_string()));
        }
        self
    }

    /// The rule's code, when this is a [`DomainError::Rule`].
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::Rule { code, .. } => Some(code),
            _ => None,
        }
    }

    pub fn external(what: &'static str, err: impl std::fmt::Display) -> Self {
        Self::External {
            what,
            reason: err.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_keeps_its_code_params_and_english_text() {
        let e = DomainError::conflict("app_port_in_use", "port 80 is already in use").with("port", 80);
        assert_eq!(e.code(), Some("app_port_in_use"));
        assert_eq!(e.to_string(), "port 80 is already in use");
        assert!(matches!(
            &e,
            DomainError::Rule { kind: RuleKind::Conflict, params, .. } if params == &[("port", "80".to_owned())]
        ));
        assert!(DomainError::Forbidden.with("x", 1).code().is_none());
    }
}
