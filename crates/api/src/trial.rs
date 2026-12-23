//! Trial mode (`LAR_TRIAL`): LarOS runs next to an existing installation on the same machine, so
//! every request that would change the machine itself is refused with
//! `403 { "code": "trial_mode" }`. Changes that stay inside LarOS's own data
//! (files, apps installed through LarOS, settings other than the time zone,
//! Wake-on-LAN devices, energy prices) keep working, and so do updates of
//! LarOS itself, which replace only its own program.
//!
//! The time zone is the one rule that is not about a whole route: `PATCH
//! /api/v1/settings` carries many fields, so the settings use case refuses only
//! a zone change (see `UpdateSettings::lock_timezone`).

use axum::Router;
use axum::extract::Request;
use axum::http::Method;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use lar_domain::DomainError;

use crate::error::ApiError;

/// Puts `routes` behind the trial rules. Apply it inside `protect`, so a
/// request without a session still gets 401 and learns nothing about the mode.
pub fn guard(routes: Router) -> Router {
    routes.route_layer(middleware::from_fn(refuse_machine_wide))
}

async fn refuse_machine_wide(request: Request, next: Next) -> Response {
    if is_machine_wide(request.method(), request.uri().path()) {
        return ApiError(DomainError::TrialMode).into_response();
    }
    next.run(request).await
}

/// The whole list of what trial mode refuses, by method and full path.
///
/// - **Network**: every write (connect, disconnect, forget, Wi-Fi on/off,
///   primary link, confirm) changes NetworkManager for the whole machine. A
///   Wi-Fi scan only asks the radio for a fresh list, so it stays allowed.
/// - **Power**: restart, shut down and the power schedule act on the machine.
///   Wake-on-LAN devices and energy prices are LarOS's own records.
/// - **Shares**: every write. Share changes rewrite LarOS's include file and
///   make Samba reload its whole configuration (the previous installation's included); the SMB
///   password route writes the system Samba user database the previous installation shares; and
///   `POST /api/v1/shares/setup` edits the `smb.conf` the previous installation serves from.
/// - **Tailscale**: every write. The client and its `serve` config belong to
///   the machine, and the previous installation can drive the same `tailscaled`.
/// - **Cloudflare**: connect and OAuth sign-in can provision a tunnel and start its connector.
/// - **SSH**: every write. Starting, stopping or limiting `sshd` changes how
///   everyone reaches the machine, the previous installation's owner included.
/// - **WireGuard**: every write. LarOS's VPN adds an interface, firewall
///   rules and IP forwarding to the machine.
/// - **Virtual machines**: every write. libvirt's system connection is shared
///   with the previous installation, whose machines LarOS lists next to its own.
/// - **Docker space**: the cleanup and the weekly cleanup switch. Docker is
///   shared with the previous installation, whose stopped containers and images LarOS cannot
///   tell apart from leftovers. The preview only reads, so it stays allowed.
/// - **UPS**: the setup installs NUT and rewrites `/etc/nut`. Its settings are
///   LarOS's own record, so they stay allowed.
/// - **App addresses**: enabling or disabling changes the tunnel's public ingress.
pub fn is_machine_wide(method: &Method, path: &str) -> bool {
    if method == Method::POST
        && matches!(
            path,
            "/api/v1/cloudflare/connect"
                | "/api/v1/cloudflare/oauth/start"
                | "/api/v1/cloudflare/oauth/finish"
        )
    {
        return true;
    }
    if !is_write(method) {
        return false;
    }
    if let Some(rest) = under(path, "/api/v1/network") {
        return rest != "/wifi/scan";
    }
    if let Some(rest) = under(path, "/api/v1/power") {
        return matches!(rest, "/restart" | "/shutdown" | "/schedule");
    }
    if under(path, "/api/v1/ups") == Some("/setup")
        || matches!(under(path, "/api/v1/cloudflare/app-addresses"), Some("" | "/"))
    {
        return true;
    }
    if let Some(rest) = under(path, "/api/v1/docker") {
        return rest != "/space/preview";
    }
    [
        "/api/v1/shares",
        "/api/v1/tailscale",
        "/api/v1/ssh",
        "/api/v1/wireguard",
        "/api/v1/vms",
    ]
    .iter()
    .any(|prefix| under(path, prefix).is_some())
}

fn is_write(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

/// The part of `path` after `prefix`, when `path` is `prefix` itself or below it.
fn under<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(prefix)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloudflare_sign_in_is_refused_but_oauth_disconnect_is_allowed() {
        for route in [
            "/api/v1/cloudflare/oauth/start",
            "/api/v1/cloudflare/oauth/finish",
        ] {
            assert!(is_machine_wide(&Method::POST, route));
        }
        assert!(!is_machine_wide(&Method::DELETE, "/api/v1/cloudflare/oauth"));
    }

    #[test]
    fn ups_setup_is_refused_but_its_settings_are_not() {
        assert!(is_machine_wide(&Method::POST, "/api/v1/ups/setup"));
        assert!(!is_machine_wide(&Method::PUT, "/api/v1/ups/settings"));
    }

    #[test]
    fn reads_are_never_refused() {
        for path in [
            "/api/v1/network/status",
            "/api/v1/power/schedule",
            "/api/v1/shares",
        ] {
            assert!(!is_machine_wide(&Method::GET, path), "{path}");
        }
    }

    #[test]
    fn network_writes_are_refused_except_scan() {
        assert!(is_machine_wide(&Method::POST, "/api/v1/network/wifi/connect"));
        assert!(is_machine_wide(
            &Method::DELETE,
            "/api/v1/network/wifi/networks/Home"
        ));
        assert!(is_machine_wide(&Method::PUT, "/api/v1/network/primary"));
        assert!(!is_machine_wide(&Method::POST, "/api/v1/network/wifi/scan"));
    }

    #[test]
    fn only_machine_power_actions_are_refused() {
        assert!(is_machine_wide(&Method::POST, "/api/v1/power/restart"));
        assert!(is_machine_wide(&Method::POST, "/api/v1/power/shutdown"));
        assert!(is_machine_wide(&Method::PUT, "/api/v1/power/schedule"));
        assert!(!is_machine_wide(
            &Method::POST,
            "/api/v1/power/wol/devices/1/wake"
        ));
        assert!(!is_machine_wide(&Method::PUT, "/api/v1/power/energy/settings"));
    }

    #[test]
    fn every_share_write_is_refused() {
        assert!(is_machine_wide(&Method::POST, "/api/v1/shares"));
        assert!(is_machine_wide(&Method::PATCH, "/api/v1/shares/3"));
        assert!(is_machine_wide(
            &Method::PUT,
            "/api/v1/shares/users/lucas/password"
        ));
        assert!(is_machine_wide(&Method::PUT, "/api/v1/shares/time-machine"));
        assert!(is_machine_wide(&Method::POST, "/api/v1/shares/setup"));
    }

    #[test]
    fn virtual_machine_changes_are_refused_but_not_the_list() {
        assert!(is_machine_wide(&Method::POST, "/api/v1/vms/haos/power"));
        assert!(is_machine_wide(&Method::DELETE, "/api/v1/vms/haos"));
        assert!(!is_machine_wide(&Method::GET, "/api/v1/vms"));
    }

    #[test]
    fn docker_cleanups_are_refused_but_not_the_preview() {
        assert!(is_machine_wide(&Method::POST, "/api/v1/docker/space/clean"));
        assert!(is_machine_wide(&Method::PUT, "/api/v1/docker/space/auto"));
        assert!(!is_machine_wide(&Method::POST, "/api/v1/docker/space/preview"));
        assert!(!is_machine_wide(&Method::GET, "/api/v1/docker/space"));
    }

    #[test]
    fn updates_of_lar_itself_stay_allowed() {
        assert!(!is_machine_wide(&Method::POST, "/api/v1/updates/check"));
        assert!(!is_machine_wide(&Method::POST, "/api/v1/updates/install"));
    }

    #[test]
    fn every_tailscale_write_is_refused() {
        assert!(is_machine_wide(&Method::POST, "/api/v1/tailscale/up"));
        assert!(is_machine_wide(&Method::DELETE, "/api/v1/tailscale/exposures/1"));
        assert!(!is_machine_wide(&Method::GET, "/api/v1/tailscale/status"));
        assert!(
            !is_machine_wide(&Method::PUT, "/api/v1/cloudflare/tunnel"),
            "LarOS's own container"
        );
    }

    #[test]
    fn ssh_changes_are_refused_but_not_the_state() {
        assert!(is_machine_wide(&Method::PUT, "/api/v1/ssh"));
        assert!(is_machine_wide(&Method::PUT, "/api/v1/wireguard"));
        assert!(is_machine_wide(&Method::POST, "/api/v1/wireguard/clients"));
        assert!(!is_machine_wide(
            &Method::GET,
            "/api/v1/wireguard/clients/1/config"
        ));
        assert!(!is_machine_wide(&Method::GET, "/api/v1/ssh"));
    }

    #[test]
    fn a_prefix_only_matches_whole_segments() {
        assert!(!is_machine_wide(&Method::POST, "/api/v1/networks"));
        assert!(!is_machine_wide(&Method::POST, "/api/v1/sharesx"));
        assert!(!is_machine_wide(&Method::POST, "/api/v1/files/upload"));
    }
}
