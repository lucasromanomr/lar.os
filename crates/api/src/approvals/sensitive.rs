//! Which changes count as sensitive: an API token makes them only once its owner allows
//! each one on the LarOS screen.

use axum::http::Method;

/// Areas where every change touches the machine itself, its reach from outside or data
/// that is hard to get back: power, disks, network, remote access, updates, sharing,
/// backups, system settings and virtual machines.
const AREAS: &[&str] = &[
    "/api/v1/app-access",
    "/api/v1/automations",
    "/api/v1/backups",
    "/api/v1/certificates",
    "/api/v1/cloud-drives",
    "/api/v1/cloudflare",
    "/api/v1/disks",
    "/api/v1/docker/space",
    "/api/v1/gateway",
    "/api/v1/migration",
    "/api/v1/network",
    "/api/v1/power",
    "/api/v1/remote-mounts",
    "/api/v1/settings",
    "/api/v1/share-links",
    "/api/v1/shares",
    // A new catalog source decides which compose files the Store installs.
    "/api/v1/store/sources",
    "/api/v1/ssh",
    "/api/v1/system",
    "/api/v1/tailscale",
    "/api/v1/updates",
    "/api/v1/vms",
    "/api/v1/wireguard",
];

/// App changes that decide what runs on the machine: an install or a custom compose
/// can ask for `privileged`, the host's network or `/` mounted, and the consent travels
/// in the request body, so only the owner may give it.
fn app_setup(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/api/v1/apps/") else {
        return false;
    };
    matches!(rest, "install" | "custom") || rest.strip_suffix("/compose").is_some_and(|id| !id.contains('/'))
}

/// Whether a token's request needs its owner's approval: any deletion (an app with its
/// data, a file for good, a VM...), any change in [`AREAS`] and app installs or compose
/// edits ([`app_setup`]). Reads never do.
pub fn sensitive(method: &Method, path: &str) -> bool {
    if method == Method::GET || method == Method::HEAD {
        return false;
    }
    if method == Method::DELETE {
        return true;
    }
    app_setup(path)
        || AREAS
            .iter()
            .any(|area| path == *area || path.strip_prefix(area).is_some_and(|rest| rest.starts_with('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletions_and_machine_changes_are_sensitive() {
        assert!(sensitive(&Method::DELETE, "/api/v1/apps/jellyfin"));
        assert!(sensitive(&Method::DELETE, "/api/v1/files/trash/3"));
        assert!(sensitive(&Method::POST, "/api/v1/power/reboot"));
        assert!(sensitive(&Method::POST, "/api/v1/system/restart"));
        assert!(sensitive(&Method::PUT, "/api/v1/network/dns"));
        assert!(sensitive(&Method::POST, "/api/v1/vms/win/power"));
        assert!(sensitive(&Method::POST, "/api/v1/apps/install"));
        assert!(sensitive(&Method::POST, "/api/v1/apps/custom"));
        assert!(sensitive(&Method::PUT, "/api/v1/apps/jellyfin/compose"));
        assert!(sensitive(&Method::POST, "/api/v1/store/sources"));
    }

    #[test]
    fn everyday_changes_and_reads_are_not() {
        assert!(!sensitive(&Method::POST, "/api/v1/apps/jellyfin/restart"));
        assert!(!sensitive(&Method::POST, "/api/v1/files/mkdir"));
        assert!(!sensitive(&Method::POST, "/api/v1/files/trash"));
        assert!(!sensitive(&Method::GET, "/api/v1/power"));
        assert!(!sensitive(&Method::POST, "/api/v1/systemd-like"));
        assert!(!sensitive(&Method::POST, "/api/v1/apps/custom/convert"));
        assert!(!sensitive(&Method::POST, "/api/v1/apps/jellyfin/compose/check"));
        assert!(!sensitive(&Method::POST, "/api/v1/store/refresh"));
    }
}
