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
    "/api/v1/ddns",
    "/api/v1/disks",
    "/api/v1/docker/space",
    "/api/v1/file-requests",
    "/api/v1/gateway",
    "/api/v1/migration",
    "/api/v1/network",
    // Where warnings go: a redirected channel would hide what happens on the server.
    "/api/v1/notifications/channels",
    "/api/v1/notifications/delivery",
    "/api/v1/power",
    "/api/v1/remote-mounts",
    "/api/v1/settings",
    "/api/v1/share-links",
    "/api/v1/shared-folders",
    "/api/v1/shares",
    // A new catalog source decides which compose files the Store installs.
    "/api/v1/store/sources",
    "/api/v1/ssh",
    "/api/v1/system",
    "/api/v1/tailscale",
    "/api/v1/updates",
    "/api/v1/ups",
    "/api/v1/vms",
    "/api/v1/wireguard",
];

/// App changes that decide what runs on the machine: an install or a custom compose
/// can ask for `privileged`, the host's network or `/` mounted, and the consent travels
/// in the request body, so only the owner may give it. Dependency changes
/// affect other projects, and moving or restoring data can replace live state.
fn app_setup(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/api/v1/apps/") else {
        return false;
    };
    matches!(rest, "install" | "custom")
        || rest.split_once('/').is_some_and(|(_, action)| {
            matches!(
                action,
                "compose"
                    | "dependencies"
                    | "protection"
                    | "protection/recover"
                    | "settings"
                    | "repair-permissions"
                    | "rollback"
            ) || action.starts_with("move-data/")
        })
}

/// Whether a token's request needs its owner's approval: any deletion (an app with its
/// data, a file for good, a VM...), any change in [`AREAS`] and app configuration or
/// data changes ([`app_setup`]) and text editor saves. Reads never do.
pub fn sensitive(method: &Method, path: &str) -> bool {
    if method == Method::GET || method == Method::HEAD {
        return false;
    }
    if method == Method::DELETE {
        return true;
    }
    path == "/api/v1/files/text"
        || app_setup(path)
        || AREAS
            .iter()
            .any(|area| path == *area || path.strip_prefix(area).is_some_and(|rest| rest.starts_with('/')))
}

#[cfg(test)]
mod tests {
    use lar_domain::api_tokens::{ApiTokenGrant, ApiTokenScope};

    use super::*;
    use crate::api_tokens::token_may;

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
        assert!(sensitive(
            &Method::PUT,
            "/api/v1/cloudflare/app-addresses/new-apps"
        ));
    }

    #[test]
    fn sharing_and_app_data_changes_require_approval_while_reads_stay_open() {
        for (method, path) in [
            (Method::PUT, "/api/v1/files/text"),
            (Method::PATCH, "/api/v1/apps/music/settings"),
            (Method::POST, "/api/v1/apps/music/repair-permissions"),
            (Method::POST, "/api/v1/apps/music/rollback"),
            (Method::POST, "/api/v1/backups/plans/4/run"),
            (Method::PUT, "/api/v1/apps/music/dependencies"),
            (Method::PUT, "/api/v1/apps/music/protection"),
            (Method::POST, "/api/v1/apps/music/protection/recover"),
            (Method::POST, "/api/v1/apps/music/move-data/ab-cd"),
            (Method::PUT, "/api/v1/app-access/users/2"),
            (Method::POST, "/api/v1/app-access/groups"),
            (Method::PUT, "/api/v1/app-access/usage/2"),
            (Method::POST, "/api/v1/file-requests"),
            (Method::POST, "/api/v1/share-links"),
            (Method::PUT, "/api/v1/shared-folders/users/2"),
            (Method::PUT, "/api/v1/backups/plans/4/replica"),
            (Method::POST, "/api/v1/backups/plans/4/replica/retry"),
            (Method::POST, "/api/v1/backups/plans/4/snapshots/abcdef12/file"),
            (
                Method::POST,
                "/api/v1/backups/plans/4/snapshots/abcdef12/test-app",
            ),
            (Method::POST, "/api/v1/backups/plans/4/snapshots/abcdef12/restore"),
        ] {
            assert!(sensitive(&method, path), "{method} {path}");
            assert!(!sensitive(&Method::GET, path));
            assert!(!sensitive(&Method::HEAD, path));
        }
        assert!(!sensitive(&Method::PUT, "/api/v1/app-accessibility/groups"));
        assert!(!sensitive(&Method::POST, "/api/v1/apps/music/compose/check"));
    }

    /// Areas with changes a token may make on its own, and why. An area with sensitive changes
    /// among them lists those in [`AREAS`] or [`app_setup`].
    const EVERYDAY: &[&str] = &[
        "/api/v1/activity",      // read only
        "/api/v1/apps",          // starting and stopping; `app_setup` holds the rest
        "/api/v1/desktop",       // the desktop layout
        "/api/v1/files",         // the Trash gives items back
        "/api/v1/imports",       // copies into the files, never over an item
        "/api/v1/links",         // bookmarks on the desktop
        "/api/v1/media",         // read only
        "/api/v1/notifications", // marking as read
        "/api/v1/store",         // refreshing the catalog
        "/api/v1/volumes",       // read only
        "/api/v1/weather",       // read only
    ];

    /// The areas `lar_api::router` mounts for signed-in users, read from its source: axum does
    /// not list the routes of a `Router`.
    fn mounted() -> Vec<String> {
        let source = include_str!("../lib.rs");
        let protected = &source[..source.find("// Trial mode refuses").unwrap()];
        protected
            .split(".nest(")
            .skip(1)
            .map(|rest| {
                let first = rest.split(',').next().unwrap().trim();
                match first {
                    "api_tokens::PREFIX" => crate::api_tokens::PREFIX.to_owned(),
                    "approvals::PREFIX" => crate::approvals::PREFIX.to_owned(),
                    "shared_folders::ACCOUNT_PREFIX" => crate::shared_folders::ACCOUNT_PREFIX.to_owned(),
                    "shared_folders::ADMIN_PREFIX" => crate::shared_folders::ADMIN_PREFIX.to_owned(),
                    "two_factor::ACCOUNT_PREFIX" => crate::two_factor::ACCOUNT_PREFIX.to_owned(),
                    "two_factor::ADMIN_PREFIX" => crate::two_factor::ADMIN_PREFIX.to_owned(),
                    "passkeys::ACCOUNT_PREFIX" => crate::passkeys::ACCOUNT_PREFIX.to_owned(),
                    literal => literal
                        .strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .unwrap_or_else(|| panic!("add {literal} to this test"))
                        .to_owned(),
                }
            })
            .collect()
    }

    /// A new area must be a decision: closed to tokens, sensitive, or everyday.
    #[test]
    fn every_area_is_classified() {
        let areas = mounted();
        assert!(areas.len() > 40, "the router's source was not understood");
        let act = ApiTokenGrant {
            token_id: 1,
            scope: ApiTokenScope::Act,
            options: Default::default(),
        };
        for area in areas {
            let closed = token_may(act, &Method::POST, &area).is_err();
            let known = closed || sensitive(&Method::POST, &area) || EVERYDAY.contains(&area.as_str());
            assert!(
                known,
                "{area}: add it to AREAS (its changes wait for the owner), to CLOSED or to EVERYDAY"
            );
        }
    }

    #[test]
    fn redirecting_names_warnings_or_the_ups_waits() {
        for (method, path) in [
            (Method::PUT, "/api/v1/ddns"),
            (Method::PUT, "/api/v1/ups/settings"),
            (Method::POST, "/api/v1/notifications/channels"),
            (Method::PATCH, "/api/v1/notifications/channels/2"),
            (Method::PUT, "/api/v1/notifications/delivery"),
        ] {
            assert!(sensitive(&method, path), "{method} {path}");
        }
        assert!(!sensitive(&Method::POST, "/api/v1/notifications/read"));
        assert!(!sensitive(&Method::POST, "/api/v1/notifications/4/read"));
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
