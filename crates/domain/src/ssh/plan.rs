//! The rule that turns "what is" and "what the owner wants" into ordered steps.

use super::{SshSettings, SshStatus};
use crate::DomainError;

/// One change to the SSH server, in the order it must happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshStep {
    /// Stop the service and keep it off at boot.
    Stop,
    /// Refuse sign-ins from outside the tailnet.
    RestrictToTailnet,
    /// Take sign-ins from every network again.
    AllowAllNetworks,
    /// Start the service and enable it at boot.
    Start,
}

/// The steps that take `now` to `wanted`. Stopping comes first and starting
/// last, so the server never takes a connection from outside the tailnet
/// while a restriction is still being put in place.
///
/// Rules: no `sshd` → `ssh_not_installed`; turning the tailnet restriction on
/// while this server is not on a tailnet → `ssh_tailnet_not_connected`, since
/// nobody could sign in at all.
pub fn plan_ssh_change(
    now: &SshStatus,
    wanted: SshSettings,
    tailnet_connected: bool,
) -> Result<Vec<SshStep>, DomainError> {
    if !now.installed {
        return Err(DomainError::unavailable_rule(
            "ssh_not_installed",
            "no OpenSSH server (sshd) on this machine",
        ));
    }
    if wanted.tailnet_only && !now.tailnet_only && !tailnet_connected {
        return Err(DomainError::conflict(
            "ssh_tailnet_not_connected",
            "connect this server to Tailscale before limiting SSH to the tailnet",
        ));
    }
    let mut steps = Vec::new();
    if !wanted.enabled && (now.running || now.enabled_at_boot) {
        steps.push(SshStep::Stop);
    }
    match (now.tailnet_only, wanted.tailnet_only) {
        (false, true) => steps.push(SshStep::RestrictToTailnet),
        (true, false) => steps.push(SshStep::AllowAllNetworks),
        _ => {}
    }
    if wanted.enabled && !now.settings().enabled {
        steps.push(SshStep::Start);
    }
    Ok(steps)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn status(running: bool, tailnet_only: bool) -> SshStatus {
        SshStatus {
            installed: true,
            running,
            enabled_at_boot: running,
            tailnet_only,
        }
    }

    fn wanted(enabled: bool, tailnet_only: bool) -> SshSettings {
        SshSettings {
            enabled,
            tailnet_only,
        }
    }

    #[test]
    fn nothing_to_do_when_already_there() {
        assert!(
            plan_ssh_change(&status(true, false), wanted(true, false), false)
                .unwrap()
                .is_empty()
        );
        assert!(
            plan_ssh_change(&status(false, true), wanted(false, true), false)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn restricts_before_starting_and_stops_before_lifting() {
        assert_eq!(
            plan_ssh_change(&status(false, false), wanted(true, true), true).unwrap(),
            [SshStep::RestrictToTailnet, SshStep::Start]
        );
        assert_eq!(
            plan_ssh_change(&status(true, true), wanted(false, false), false).unwrap(),
            [SshStep::Stop, SshStep::AllowAllNetworks]
        );
    }

    #[test]
    fn a_half_on_service_is_completed_or_stopped() {
        // Running but not enabled at boot: "on" enables it, "off" stops it.
        let half = SshStatus {
            installed: true,
            running: true,
            enabled_at_boot: false,
            tailnet_only: false,
        };
        assert_eq!(
            plan_ssh_change(&half, wanted(true, false), false).unwrap(),
            [SshStep::Start]
        );
        assert_eq!(
            plan_ssh_change(&half, wanted(false, false), false).unwrap(),
            [SshStep::Stop]
        );
    }

    #[test]
    fn refuses_the_restriction_without_a_tailnet() {
        let e = plan_ssh_change(&status(true, false), wanted(true, true), false).unwrap_err();
        assert_eq!(e.code(), Some("ssh_tailnet_not_connected"));
        // Already restricted: switching SSH off and on again stays allowed.
        assert_eq!(
            plan_ssh_change(&status(true, true), wanted(false, true), false).unwrap(),
            [SshStep::Stop]
        );
    }

    #[test]
    fn refuses_without_sshd() {
        let e = plan_ssh_change(&SshStatus::default(), wanted(true, false), true).unwrap_err();
        assert_eq!(e.code(), Some("ssh_not_installed"));
    }
}
