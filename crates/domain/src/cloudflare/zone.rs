//! Cloudflare zones and DNS records, as far as publishing needs them.

/// A DNS zone the API token can see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub id: String,
    pub name: String,
}

/// An existing DNS record for a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsRecord {
    pub id: String,
    /// `A`, `CNAME`, …
    pub kind: String,
    pub content: String,
    /// Whether Cloudflare proxies requests for the record.
    pub proxied: bool,
}

impl DnsRecord {
    /// Whether Cloudflare already proxies the name to the required tunnel.
    pub fn is_proxied_cname_to(&self, target: &str) -> bool {
        self.kind == "CNAME"
            && self.proxied
            && self.content.trim_end_matches('.').eq_ignore_ascii_case(target)
    }
}

/// The zone that holds `hostname`: the longest zone name it ends with, on a
/// label boundary (`home.example.com` is in `example.com`, `badexample.com` is not).
pub fn zone_for<'a>(hostname: &str, zones: &'a [Zone]) -> Option<&'a Zone> {
    zones
        .iter()
        .filter(|z| hostname == z.name || hostname.ends_with(&format!(".{}", z.name)))
        .max_by_key(|z| z.name.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str) -> Zone {
        Zone {
            id: name.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn longest_suffix_on_label_boundaries() {
        let zones = [zone("example.com"), zone("home.example.com"), zone("other.org")];
        assert_eq!(
            zone_for("tv.home.example.com", &zones).unwrap().name,
            "home.example.com"
        );
        assert_eq!(zone_for("tv.example.com", &zones).unwrap().name, "example.com");
        assert_eq!(zone_for("example.com", &zones).unwrap().name, "example.com");
        assert!(zone_for("badexample.com", &zones).is_none());
        assert!(zone_for("tv.example.net", &zones).is_none());
    }
}
