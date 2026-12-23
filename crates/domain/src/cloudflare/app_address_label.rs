//! Validates custom app labels against the selected tunnel scope.

use crate::DomainError;
use crate::gateway::Hostname;

use super::AppAddressScope;

/// A normalized DNS label that can name an app in its validated scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressLabel(String);

impl AppAddressLabel {
    /// Checks syntax and names reserved by LarOS before the label can be used.
    pub fn parse(raw: &str, scope: &AppAddressScope) -> Result<Self, DomainError> {
        let bytes = raw.as_bytes();
        if raw.is_empty()
            || raw.len() > scope.label_limit()
            || raw.starts_with('-')
            || raw.ends_with('-')
            || !bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-')
            || bytes.get(2..4) == Some(b"--")
        {
            return Err(DomainError::invalid(
                "app_address_label_invalid",
                "use an address name with letters, numbers and hyphens in the middle",
            ));
        }
        let label = raw.to_ascii_lowercase();
        let laros_label = scope.laros_name().as_str().split('.').next();
        let apex_alias = scope.laros_name() == scope.zone() && label == "laros";
        if matches!(label.as_str(), "larosapp" | "www") || laros_label == Some(label.as_str()) || apex_alias {
            return Err(DomainError::invalid(
                "app_address_label_reserved",
                "this name is reserved, choose a different one",
            ));
        }
        Ok(Self(label))
    }

    /// Returns the lowercase label used in storage and DNS.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Joins the label with the zone after checking it still fits the given scope.
    pub fn hostname(&self, scope: &AppAddressScope) -> Result<Hostname, DomainError> {
        Self::parse(self.as_str(), scope)?;
        Hostname::parse(&format!("{}.{}", self.as_str(), scope.zone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(name: &str, zone: &str) -> AppAddressScope {
        AppAddressScope::new(Hostname::parse(name).unwrap(), Hostname::parse(zone).unwrap()).unwrap()
    }

    #[test]
    fn validates_one_label_and_reserves_the_current_laros_name() {
        let scope = scope("home.example.com", "example.com");
        let longest = "a".repeat(63);
        let too_long = "a".repeat(64);
        for (raw, label) in [
            ("TV", "tv"),
            ("9", "9"),
            ("Radio-2", "radio-2"),
            ("a--b", "a--b"),
            (&longest, &longest),
            ("laros", "laros"),
        ] {
            let parsed = AppAddressLabel::parse(raw, &scope).unwrap();
            assert_eq!(parsed.as_str(), label);
            assert_eq!(
                parsed.hostname(&scope).unwrap().as_str(),
                format!("{label}.example.com")
            );
        }
        for raw in [
            "",
            "-a",
            "a-",
            "a_b",
            "xn--tv",
            "ab--c",
            "tv.example.com",
            " tv",
            "é",
            &too_long,
        ] {
            assert_eq!(
                AppAddressLabel::parse(raw, &scope).unwrap_err().code(),
                Some("app_address_label_invalid"),
                "{raw:?}"
            );
        }
        for raw in ["HoMe", "LAROSAPP", "www"] {
            assert_eq!(
                AppAddressLabel::parse(raw, &scope).unwrap_err().code(),
                Some("app_address_label_reserved")
            );
        }
    }

    #[test]
    fn checks_the_apex_reservation_and_full_hostname_length() {
        let short_apex = scope("example.com", "example.com");
        assert_eq!(
            AppAddressLabel::parse("example", &short_apex).unwrap_err().code(),
            Some("app_address_label_reserved")
        );
        let part = "a".repeat(63);
        let zone = format!("{part}.{part}.{part}.example.com");
        let apex = scope(&zone, &zone);
        let largest = "t".repeat(252 - zone.len());
        assert_eq!(
            AppAddressLabel::parse(&largest, &apex)
                .unwrap()
                .hostname(&apex)
                .unwrap()
                .as_str()
                .len(),
            253
        );
        assert_eq!(
            AppAddressLabel::parse(&(largest + "t"), &apex)
                .unwrap_err()
                .code(),
            Some("app_address_label_invalid")
        );
        assert_eq!(
            AppAddressLabel::parse("LaRoS", &apex).unwrap_err().code(),
            Some("app_address_label_reserved")
        );
    }
}
