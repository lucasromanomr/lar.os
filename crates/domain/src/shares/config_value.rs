use std::fmt;

use crate::DomainError;

/// Text that can be written as one `smb.conf` value without changing its meaning.
///
/// `smb.conf` has no quoting: a line break would start a new parameter or
/// section, a trailing `\` joins the next line, `%` starts a macro such as
/// `%U`, and surrounding whitespace is dropped. So instead of escaping, those
/// are refused; what is left is written verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigValue(String);

impl ConfigValue {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        if raw.is_empty() {
            return Err(DomainError::Invalid("a Samba value cannot be empty".into()));
        }
        if let Some(c) = raw
            .chars()
            .find(|c| c.is_control() || matches!(c, '%' | '\\' | '"'))
        {
            return Err(DomainError::Invalid(format!(
                "{} cannot be used in a share: it contains {c:?}",
                raw.escape_debug()
            )));
        }
        if raw.trim() != raw {
            return Err(DomainError::Invalid(
                "a Samba value cannot start or end with whitespace".into(),
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ConfigValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_ordinary_paths_with_spaces_and_accents() {
        let v = ConfigValue::parse("/DATA/Fotos de Família/2024 [old]").unwrap();
        assert_eq!(v.as_str(), "/DATA/Fotos de Família/2024 [old]");
    }

    #[test]
    fn refuses_what_would_change_the_config() {
        for bad in [
            "",
            "/DATA/a\n[evil]\npath = /",
            "/DATA/a\rb",
            "/DATA/a\\",
            "/DATA/%U",
            "/DATA/\"x\"",
            " /DATA",
            "/DATA/trailing ",
            "/DATA/\u{0}",
            "/DATA/\t",
        ] {
            assert!(ConfigValue::parse(bad).is_err(), "{bad:?}");
        }
    }
}
