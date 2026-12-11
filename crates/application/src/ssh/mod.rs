//! Use cases of the SSH group in Settings > Advanced: read the state and
//! switch the server and its tailnet restriction (`docs/features/ssh.md`).

#[cfg(test)]
pub(crate) mod fakes;
mod get_ssh_access;
mod update_ssh_access;

use lar_domain::tailscale::TailscaleState;

use crate::tailscale::GetTailscaleStatus;

pub use get_ssh_access::{GetSshAccess, SshAccess};
pub use update_ssh_access::UpdateSshAccess;

/// Whether this server has a tailnet address now. A Tailscale client that
/// cannot be read counts as "not connected": the restriction is then refused
/// rather than risk locking everyone out.
async fn tailnet_connected(tailscale: &GetTailscaleStatus) -> bool {
    match tailscale.execute().await {
        Ok(s) => s.state == TailscaleState::Running && !s.ips.is_empty(),
        Err(e) => {
            tracing::warn!(error = %e, "could not read the Tailscale state");
            false
        }
    }
}
