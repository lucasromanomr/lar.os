//! Facts about this machine that app installs need.

/// Docker's name for this machine's processor, as app catalogs list it.
pub fn docker_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "386",
        other => other,
    }
}

/// The machine's IANA time zone (`$TZ`, `/etc/timezone` or the `/etc/localtime`
/// link), `UTC` when none can be read. Read once at start.
pub fn host_timezone() -> String {
    let from_env = std::env::var("TZ")
        .ok()
        .map(|tz| tz.trim_start_matches(':').to_owned());
    let from_file = || {
        std::fs::read_to_string("/etc/timezone")
            .ok()
            .map(|s| s.trim().to_owned())
    };
    let from_link = || {
        let target = std::fs::read_link("/etc/localtime").ok()?;
        let target = target.to_string_lossy();
        target.split_once("zoneinfo/").map(|(_, zone)| zone.to_owned())
    };
    [from_env, from_file(), from_link()]
        .into_iter()
        .flatten()
        .find(|tz| is_zone_name(tz))
        .unwrap_or_else(|| "UTC".into())
}

fn is_zone_name(tz: &str) -> bool {
    !tz.is_empty()
        && tz.len() <= 64
        && !tz.starts_with('/')
        && !tz.contains("..")
        && tz
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(!["x86_64", "aarch64"].contains(&docker_arch()));
        assert!(is_zone_name("America/Sao_Paulo") && is_zone_name("Etc/GMT+3"));
        assert!(!is_zone_name("") && !is_zone_name("/usr/share/zoneinfo/UTC") && !is_zone_name("a b"));
        assert!(is_zone_name(&host_timezone()));
    }
}
