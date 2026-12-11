//! What the owner chose when turning Tailscale on.

use super::{AuthKey, DeviceName};

/// Options for `tailscale up`. Each run states all of them, so turning one off
/// really turns it off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpOptions {
    /// Sign in with a key instead of a browser link.
    pub auth_key: Option<AuthKey>,
    /// Name on the tailnet; the client picks the machine name when absent.
    pub hostname: Option<DeviceName>,
    /// Tailscale SSH into the server.
    pub ssh: bool,
    /// Offer the home internet connection to tailnet devices (needs admin approval).
    pub exit_node: bool,
    /// Offer the home network to tailnet devices (needs admin approval).
    pub advertise_lan: bool,
}
