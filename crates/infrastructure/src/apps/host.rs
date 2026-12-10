//! Facts about the host machine that installs need.

/// Docker's platform name for this machine's processor.
pub fn docker_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "arm" => "arm",
        "x86" => "386",
        other => other,
    }
}

/// The server's IANA time zone: `TZ`, then `/etc/timezone`, then the target of
/// the `/etc/localtime` link, else `UTC`. Reads small files; call it at start.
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

/// Accepts names like `America/Sao_Paulo` or `UTC`; anything else is ignored.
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
    fn arch_is_a_docker_name() {
        assert!(!docker_arch().is_empty());
        assert_ne!(docker_arch(), "x86_64");
        assert_ne!(docker_arch(), "aarch64");
    }

    #[test]
    fn zone_names() {
        assert!(is_zone_name("America/Sao_Paulo"));
        assert!(is_zone_name("Etc/GMT+3"));
        assert!(!is_zone_name(""));
        assert!(!is_zone_name("/usr/share/zoneinfo/UTC"));
        assert!(!is_zone_name("a b"));
        assert!(is_zone_name(&host_timezone()));
    }
}
