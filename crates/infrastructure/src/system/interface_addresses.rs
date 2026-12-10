//! The machine's host name (from `/proc`) and the addresses of its network interfaces.

use std::net::IpAddr;
use std::path::PathBuf;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::system::AddressProbe;

/// Reads the host name from `<proc>/sys/kernel/hostname` and the interface addresses with
/// `if-addrs`.
///
/// Why `if-addrs` and not `/proc/net/fib_trie` + `/proc/net/if_inet6` or `ip -j address`: the
/// crate is already in the workspace (the certificates feature uses it), answers with typed
/// addresses for every interface (Ethernet, Wi-Fi, `tailscale0`, Docker bridges), needs no
/// text format of our own to parse and starts no process. The `unsafe` `getifaddrs` call lives
/// inside the crate, not in this workspace.
#[derive(Debug, Clone)]
pub struct InterfaceAddressProbe {
    proc_root: PathBuf,
}

impl Default for InterfaceAddressProbe {
    fn default() -> Self {
        Self::with_proc_root("/proc")
    }
}

impl InterfaceAddressProbe {
    /// Points the host-name read at another `/proc`, for tests.
    pub fn with_proc_root(proc_root: impl Into<PathBuf>) -> Self {
        Self {
            proc_root: proc_root.into(),
        }
    }
}

#[async_trait]
impl AddressProbe for InterfaceAddressProbe {
    async fn hostname(&self) -> Result<String, DomainError> {
        let raw = tokio::fs::read_to_string(self.proc_root.join("sys/kernel/hostname"))
            .await
            .map_err(|e| DomainError::Read {
                what: "host name",
                reason: e.to_string(),
            })?;
        Ok(raw.trim().to_owned())
    }

    async fn interface_ips(&self) -> Result<Vec<IpAddr>, DomainError> {
        // One netlink round trip that answers in microseconds; not worth a blocking thread.
        let interfaces =
            if_addrs::get_if_addrs().map_err(|e| DomainError::external("network interfaces", e))?;
        Ok(interfaces.into_iter().map(|i| i.ip()).collect())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn reads_the_host_name_from_proc() {
        let proc = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(proc.path().join("sys/kernel")).unwrap();
        std::fs::write(proc.path().join("sys/kernel/hostname"), "larpi\n").unwrap();
        let probe = InterfaceAddressProbe::with_proc_root(proc.path());
        assert_eq!(probe.hostname().await.unwrap(), "larpi");
    }

    #[tokio::test]
    async fn missing_host_name_is_a_read_error() {
        let proc = tempfile::tempdir().unwrap();
        let probe = InterfaceAddressProbe::with_proc_root(proc.path());
        assert!(matches!(probe.hostname().await, Err(DomainError::Read { .. })));
    }

    #[tokio::test]
    async fn lists_this_machines_interfaces() {
        let ips = InterfaceAddressProbe::default().interface_ips().await.unwrap();
        // Every Linux machine has at least the loopback interface.
        assert!(ips.iter().any(IpAddr::is_loopback), "{ips:?}");
    }
}
