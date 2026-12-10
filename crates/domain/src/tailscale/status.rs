//! Where the Tailscale client stands, as the UI shows it.

use std::net::IpAddr;

/// The client's state, from "not there at all" to "connected".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailscaleState {
    /// No `tailscale` program on the server.
    NotInstalled,
    /// Installed, but the `tailscaled` service does not answer.
    ServiceDown,
    /// The kernel has no `/dev/net/tun`, so Tailscale cannot run here.
    MissingTun,
    /// Running but not signed in; `auth_url` holds the link when a sign-in is in progress.
    NeedsLogin,
    /// Signed in and connecting.
    Starting,
    /// Connected to the tailnet.
    Running,
    /// Signed in but turned off.
    Stopped,
}

/// Another device on the tailnet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailscalePeer {
    pub name: String,
    /// Full MagicDNS name without the trailing dot.
    pub dns_name: String,
    pub os: String,
    pub online: bool,
    pub ips: Vec<IpAddr>,
}

/// Everything the status screen needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailscaleStatus {
    pub state: TailscaleState,
    pub auth_url: Option<String>,
    pub hostname: Option<String>,
    /// `<machine>.<tailnet>.ts.net`, without the trailing dot.
    pub dns_name: Option<String>,
    pub ips: Vec<IpAddr>,
    pub tailnet: Option<String>,
    /// HTTPS certificates are enabled for the tailnet (admin console setting).
    pub https_enabled: bool,
    pub peers: Vec<TailscalePeer>,
}

impl TailscaleStatus {
    /// A status with only a state, for the cases where the client tells nothing more.
    pub fn only(state: TailscaleState) -> Self {
        Self {
            state,
            auth_url: None,
            hostname: None,
            dns_name: None,
            ips: Vec::new(),
            tailnet: None,
            https_enabled: false,
            peers: Vec::new(),
        }
    }

    /// The `ts.net` name to request a certificate for, when the tailnet allows it.
    pub fn certificate_name(&self) -> Option<&str> {
        (self.state == TailscaleState::Running && self.https_enabled)
            .then_some(self.dns_name.as_deref())
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certificate_only_when_running_with_https() {
        let mut s = TailscaleStatus::only(TailscaleState::Running);
        s.dns_name = Some("lar.tail1.ts.net".into());
        assert_eq!(s.certificate_name(), None);
        s.https_enabled = true;
        assert_eq!(s.certificate_name(), Some("lar.tail1.ts.net"));
        s.state = TailscaleState::Stopped;
        assert_eq!(s.certificate_name(), None);
    }
}
