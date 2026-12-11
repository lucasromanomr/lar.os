use std::fmt;

use crate::DomainError;

/// An email address as people type it: `name@host.tld`, no display name, no spaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailAddress(String);

impl EmailAddress {
    /// Checks the shape only; whether the mailbox exists shows when sending.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let s = raw.trim();
        let bad = || DomainError::invalid("email_invalid", format!("{s:?} is not an email address"));
        let (local, host) = s.rsplit_once('@').ok_or_else(bad)?;
        let ok = !local.is_empty()
            && s.len() <= 254
            && host.contains('.')
            && !host.starts_with('.')
            && !host.ends_with('.')
            && !s
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || "<>,;\"".contains(c))
            && !local.contains('@');
        if ok { Ok(Self(s.to_owned())) } else { Err(bad()) }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for EmailAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain_addresses() {
        assert_eq!(
            EmailAddress::parse(" lucas@example.com ").unwrap().as_str(),
            "lucas@example.com"
        );
        assert!(EmailAddress::parse("a.b+tag@mail.example.com.br").is_ok());
    }

    #[test]
    fn refuses_other_shapes() {
        for bad in [
            "",
            "lucas",
            "lucas@host",
            "@x.com",
            "a b@x.com",
            "Lucas <l@x.com>",
            "a@x.com,b@y.com",
            "a@.com",
        ] {
            assert!(EmailAddress::parse(bad).is_err(), "{bad}");
        }
    }
}
