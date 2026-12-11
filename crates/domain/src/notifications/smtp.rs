use std::fmt;

use super::EmailAddress;
use crate::DomainError;

/// How the connection to the mail server is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpSecurity {
    /// Plain connection upgraded with STARTTLS (usually port 587).
    StartTls,
    /// TLS from the first byte (usually port 465).
    Tls,
    /// No encryption: only for a relay on the home network.
    None,
}

impl SmtpSecurity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StartTls => "starttls",
            Self::Tls => "tls",
            Self::None => "none",
        }
    }

    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "starttls" => Ok(Self::StartTls),
            "tls" => Ok(Self::Tls),
            "none" => Ok(Self::None),
            _ => Err(DomainError::Invalid(format!("unknown SMTP security {s:?}"))),
        }
    }
}

/// The mail server email channels send through.
#[derive(Clone, PartialEq, Eq)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    /// Empty when the server takes mail without signing in.
    pub username: Option<String>,
    pub password: Option<String>,
    /// The sender address the messages carry.
    pub from: EmailAddress,
}

impl SmtpSettings {
    /// Checks the host and port; the rest is already typed.
    pub fn new(
        host: &str,
        port: u16,
        security: SmtpSecurity,
        username: Option<String>,
        password: Option<String>,
        from: EmailAddress,
    ) -> Result<Self, DomainError> {
        let host = host.trim();
        let host_ok = !host.is_empty()
            && host.len() <= 253
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c));
        if !host_ok {
            return Err(DomainError::invalid(
                "smtp_host_invalid",
                "not a mail server name",
            ));
        }
        if port == 0 {
            return Err(DomainError::invalid(
                "smtp_port_invalid",
                "the mail server port is 1 to 65535",
            ));
        }
        let username = username.map(|u| u.trim().to_owned()).filter(|u| !u.is_empty());
        let password = password.filter(|p| !p.is_empty());
        Ok(Self {
            host: host.to_owned(),
            port,
            security,
            username,
            password,
            from,
        })
    }
}

impl fmt::Debug for SmtpSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpSettings")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("security", &self.security)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "***"))
            .field("from", &self.from)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from() -> EmailAddress {
        EmailAddress::parse("lar@example.com").unwrap()
    }

    #[test]
    fn checks_host_and_port_and_hides_the_password() {
        let s = SmtpSettings::new(
            "smtp.gmail.com",
            587,
            SmtpSecurity::StartTls,
            Some(" me ".into()),
            Some("pw".into()),
            from(),
        )
        .unwrap();
        assert_eq!(s.username.as_deref(), Some("me"));
        assert!(!format!("{s:?}").contains("pw\""));
        assert!(SmtpSettings::new("bad host", 25, SmtpSecurity::None, None, None, from()).is_err());
        assert!(SmtpSettings::new("x", 0, SmtpSecurity::None, None, None, from()).is_err());
        let anon = SmtpSettings::new(
            "relay",
            25,
            SmtpSecurity::None,
            Some(String::new()),
            Some(String::new()),
            from(),
        )
        .unwrap();
        assert_eq!((anon.username, anon.password), (None, None));
    }

    #[test]
    fn security_round_trips() {
        for s in [SmtpSecurity::StartTls, SmtpSecurity::Tls, SmtpSecurity::None] {
            assert_eq!(SmtpSecurity::parse(s.as_str()).ok(), Some(s));
        }
    }
}
