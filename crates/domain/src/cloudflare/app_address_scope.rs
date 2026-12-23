//! Stable names for automatic app addresses within one Cloudflare zone.

use crate::DomainError;
use crate::gateway::Hostname;

const HASH_LEN: usize = 8;
const LABEL_MAX: usize = 63;
const HOSTNAME_MAX: usize = 253;

/// One published LarOS name and the zone that supplies its app addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressScope {
    laros_name: Hostname,
    zone: Hostname,
}

impl AppAddressScope {
    /// Checks Universal SSL depth and leaves room for a hashed app label.
    pub fn new(laros_name: Hostname, zone: Hostname) -> Result<Self, DomainError> {
        let scope = Self { laros_name, zone };
        if scope.first_label().is_none_or(|label| label.contains('.')) {
            return Err(DomainError::invalid(
                "app_addresses_name_depth",
                "choose the zone apex or a LarOS name one label below it",
            ));
        }
        if scope.label_limit() < HASH_LEN + 3 + "laros".len() {
            return Err(DomainError::invalid(
                "app_addresses_zone_too_long",
                "the zone name leaves too little room for app addresses",
            ));
        }
        Ok(scope)
    }

    /// The LarOS name used as the entry point for apps in this zone.
    pub fn laros_name(&self) -> &Hostname {
        &self.laros_name
    }

    /// The zone whose names the wildcard can reach.
    pub fn zone(&self) -> &Hostname {
        &self.zone
    }

    /// The name used by the wildcard ingress rule and CNAME.
    pub fn wildcard(&self) -> String {
        format!("*.{}", self.zone)
    }

    /// Checks the apex and subdomains using the DNS label boundary.
    pub fn contains(&self, name: &Hostname) -> bool {
        name == &self.zone || self.subdomain(name).is_some()
    }

    /// Whether the name has the shape of an automatic address in this zone.
    pub fn may_name_app(&self, name: &Hostname) -> bool {
        self.subdomain(name).is_some_and(|label| {
            !label.contains('.')
                && label
                    .strip_suffix(self.suffix())
                    .is_some_and(|prefix| prefix.strip_suffix('-').is_some_and(|slug| !slug.is_empty()))
        })
    }

    /// Generates a DNS name from the original app id, without using the app title.
    pub fn app_hostname(&self, app_id: &str) -> Result<Hostname, DomainError> {
        let suffix = self.suffix();
        let slug_limit = self.label_limit() - suffix.len() - 1;
        let slug: String = app_id
            .chars()
            .map(|c| match c {
                'a'..='z' | 'A'..='Z' | '0'..='9' => c.to_ascii_lowercase(),
                _ => '-',
            })
            .collect();
        let slug = slug.trim_matches('-');
        if slug == app_id && !slug.is_empty() && slug.len() <= slug_limit {
            return Hostname::parse(&format!("{slug}-{suffix}.{}", self.zone));
        }
        let slug = &slug[..slug.len().min(slug_limit - HASH_LEN - 1)];
        let slug = slug.trim_end_matches('-');
        let slug = if slug.is_empty() { "a" } else { slug };
        Hostname::parse(&format!("{slug}-{:08x}-{suffix}.{}", fnv1a(app_id), self.zone))
    }

    fn subdomain<'a>(&self, name: &'a Hostname) -> Option<&'a str> {
        name.as_str().strip_suffix(self.zone.as_str())?.strip_suffix('.')
    }

    fn first_label(&self) -> Option<&str> {
        if self.laros_name == self.zone {
            Some("laros")
        } else {
            self.subdomain(&self.laros_name)
        }
    }

    fn suffix(&self) -> &str {
        let label = self.first_label().unwrap_or("laros");
        // Reserve one slug character, two separators and the hash even for a long LarOS label.
        label[..label.len().min(self.label_limit() - HASH_LEN - 3)].trim_end_matches('-')
    }

    fn label_limit(&self) -> usize {
        LABEL_MAX.min((HOSTNAME_MAX - 1).saturating_sub(self.zone.as_str().len()))
    }
}

// FNV-1a over the original UTF-8 bytes keeps the suffix stable across builds and
// restarts. A hash collision is possible and must be rejected during resolution.
fn fnv1a(app_id: &str) -> u32 {
    app_id.bytes().fold(0x811c9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x01000193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(name: &str) -> Hostname {
        Hostname::parse(name).unwrap()
    }

    #[test]
    fn uses_the_published_label_or_laros_at_the_apex() {
        let zone = host("example.com");
        for (name, want) in [
            ("home.example.com", "jellyfin-home.example.com"),
            ("example.com", "jellyfin-laros.example.com"),
        ] {
            let scope = AppAddressScope::new(host(name), zone.clone()).unwrap();
            assert_eq!(scope.app_hostname("jellyfin").unwrap().as_str(), want);
        }
        for name in ["home.deep.example.com", "badexample.com"] {
            assert!(matches!(
                AppAddressScope::new(host(name), zone.clone()),
                Err(DomainError::Rule {
                    code: "app_addresses_name_depth",
                    ..
                })
            ));
        }
    }

    #[test]
    fn hashes_every_changed_slug_using_the_original_bytes() {
        let scope = AppAddressScope::new(host("lar.example.com"), host("example.com")).unwrap();
        let addresses: std::collections::BTreeSet<_> = ["a-b", "a_b", "A-B", "-a-b-", "a b", "…"]
            .into_iter()
            .map(|id| scope.app_hostname(id).unwrap())
            .collect();
        assert_eq!(addresses.len(), 6);
        assert_eq!(
            scope.app_hostname("Hello").unwrap().as_str(),
            "hello-f55c314b-lar.example.com"
        );
    }

    #[test]
    fn truncation_keeps_hash_and_dns_limits() {
        let label = "s".repeat(63);
        let zone = host(&format!("{label}.{label}.{label}.example.com"));
        let scope = AppAddressScope::new(host(&format!("{}.{}", "z".repeat(48), zone)), zone).unwrap();
        let prefix = "a".repeat(62);
        let first = scope.app_hostname(&format!("{prefix}b")).unwrap();
        let second = scope.app_hostname(&format!("{prefix}c")).unwrap();
        assert_ne!(first, second);
        assert_eq!(first.as_str().len(), 253);
        assert!(first.as_str().split('.').all(|label| label.len() <= 63));
    }
}
