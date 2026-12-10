use std::net::IpAddr;
use std::time::Duration;

/// How long a server certificate from the local authority lasts.
pub const LOCAL_CERT_VALIDITY: Duration = Duration::from_secs(90 * 24 * 3600);

/// The names the local certificate must cover: `<host>.local`, `localhost` and
/// every private address. Never the bare host name: the authority may only sign
/// reserved local namespaces, and a bare `app` constraint would also allow every
/// public `*.app` name (RFC 5280 name constraints include subdomains). Sorted and without repeats, so two
/// lists compare equal when they cover the same names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalNames {
    pub dns: Vec<String>,
    pub ips: Vec<IpAddr>,
}

impl LocalNames {
    pub fn new(hostname: &str, mut ips: Vec<IpAddr>) -> Self {
        let host = hostname.trim().trim_end_matches(".local").to_ascii_lowercase();
        let mut dns = vec!["localhost".to_owned()];
        if is_label(&host) {
            dns.push(format!("{host}.local"));
        }
        dns.sort();
        dns.dedup();
        ips.retain(|ip| !ip.is_loopback() && !ip.is_unspecified());
        ips.push(IpAddr::from([127, 0, 0, 1]));
        ips.sort();
        ips.dedup();
        Self { dns, ips }
    }

    /// All names as strings, the way they are stored with the certificate.
    pub fn all(&self) -> Vec<String> {
        self.dns
            .iter()
            .cloned()
            .chain(self.ips.iter().map(IpAddr::to_string))
            .collect()
    }
}

/// One DNS label: letters, digits, inner hyphens.
fn is_label(s: &str) -> bool {
    (1..=63).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_host_mdns_localhost_and_addresses() {
        let names = LocalNames::new(
            "Lar",
            vec!["192.168.0.2".parse().unwrap(), "127.0.0.1".parse().unwrap()],
        );
        assert_eq!(names.dns, ["lar.local", "localhost"]);
        assert_eq!(
            names.all(),
            ["lar.local", "localhost", "127.0.0.1", "192.168.0.2"]
        );
    }

    #[test]
    fn odd_host_names_are_left_out() {
        let names = LocalNames::new("my_box", vec![]);
        assert_eq!(names.dns, ["localhost"]);
        assert_eq!(
            LocalNames::new("lar.local", vec![]).dns,
            ["lar.local", "localhost"]
        );
    }
}
