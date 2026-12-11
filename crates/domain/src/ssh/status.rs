//! What the SSH server looks like now, and what the owner asks it to be.

/// The OpenSSH server as the machine reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SshStatus {
    /// An `sshd` program exists on the machine.
    pub installed: bool,
    /// The service (or its socket) takes connections now.
    pub running: bool,
    /// The service starts again after a reboot.
    pub enabled_at_boot: bool,
    /// LarOS's rule that refuses sign-ins from outside the tailnet is in place.
    pub tailnet_only: bool,
}

impl SshStatus {
    /// The two switches the owner sees: on (running and at boot) and tailnet only.
    pub fn settings(&self) -> SshSettings {
        SshSettings {
            enabled: self.running && self.enabled_at_boot,
            tailnet_only: self.tailnet_only,
        }
    }
}

/// The two switches of the SSH group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SshSettings {
    /// Running now and after every reboot; off means stopped and kept off.
    pub enabled: bool,
    /// Sign-ins only from tailnet addresses (and the server itself).
    pub tailnet_only: bool,
}
