//! Recognises HTTP services that point at this LarOS server.

use std::net::{IpAddr, Ipv6Addr};

/// Whether a cloudflared HTTP origin points at the LarOS port on this host.
pub fn reaches_laros(service: &str, port: u16, own_ips: &[IpAddr]) -> bool {
    let Some((scheme, authority)) = service.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    // Cloudflared routes URI paths with ingress, separately from the origin.
    let authority = authority.strip_suffix('/').unwrap_or(authority);
    let (host, suffix) = if let Some(v6) = authority.strip_prefix('[') {
        let Some((host, suffix)) = v6.split_once(']') else {
            return false;
        };
        let Ok(ip) = host.parse::<Ipv6Addr>() else {
            return false;
        };
        (Some(IpAddr::V6(ip)), suffix)
    } else {
        let (host, suffix) = authority
            .split_once(':')
            .map_or((authority, ""), |(host, _)| (host, &authority[host.len()..]));
        let ip = host.parse::<IpAddr>().ok();
        if host.eq_ignore_ascii_case("localhost") || ip.is_some_and(|ip| ip.is_ipv4()) {
            (ip, suffix)
        } else {
            return false;
        }
    };
    let origin_port = if suffix.is_empty() {
        Some(80)
    } else {
        suffix
            .strip_prefix(':')
            .filter(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|digits| digits.parse::<u16>().ok())
    };
    port != 0
        && origin_port == Some(port)
        && host.is_none_or(|ip| !ip.is_unspecified() && (ip.is_loopback() || own_ips.contains(&ip)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_http_only_on_the_local_laros_listener() {
        let ips = ["192.0.2.4".parse().unwrap(), "2001:db8::4".parse().unwrap()];
        for service in [
            "HTTP://localhost:3000",
            "http://127.33.2.1:3000",
            "http://[::1]:3000",
            "http://192.0.2.4:3000",
            "http://[2001:db8::4]:3000/",
        ] {
            assert!(reaches_laros(service, 3000, &ips), "{service}");
        }
        assert!(reaches_laros("http://localhost", 80, &ips));
        assert!(!reaches_laros("http://localhost", 3000, &ips));
        for service in [
            "https://localhost:3000",
            "http://localhost:3001",
            "http://192.0.2.5:3000",
            "http://::1:3000",
            "http://localhost:+3000",
            "http://localhost:",
            "http://localhost:65536",
            "http://localhost:3000/path",
            "http://user@localhost:3000",
            "http://127.1:3000",
            "http://[::1]x:3000",
            "http://localhost:3000?x",
            "http_status:404",
        ] {
            assert!(!reaches_laros(service, 3000, &ips), "{service}");
        }
    }
}
