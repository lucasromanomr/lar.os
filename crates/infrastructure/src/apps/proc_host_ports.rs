use std::collections::BTreeSet;
use std::path::PathBuf;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::HostPorts;

/// Socket tables to read, with the state that means "port in use":
/// `0A` is LISTEN for TCP, `07` an open (unconnected) UDP socket.
const TABLES: [(&str, &str); 4] = [("tcp", "0A"), ("tcp6", "0A"), ("udp", "07"), ("udp6", "07")];

/// Ports in use on this machine, from `/proc/net/{tcp,udp}{,6}`.
#[derive(Debug, Clone)]
pub struct ProcHostPorts {
    proc_root: PathBuf,
}

impl Default for ProcHostPorts {
    fn default() -> Self {
        Self::new("/proc")
    }
}

impl ProcHostPorts {
    /// Reads another `/proc` (tests use a fake one).
    pub fn new(proc_root: impl Into<PathBuf>) -> Self {
        Self {
            proc_root: proc_root.into(),
        }
    }
}

#[async_trait]
impl HostPorts for ProcHostPorts {
    async fn taken(&self) -> Result<BTreeSet<u16>, DomainError> {
        let mut ports = BTreeSet::new();
        for (table, state) in TABLES {
            match tokio::fs::read_to_string(self.proc_root.join("net").join(table)).await {
                Ok(text) => ports.extend(ports_in(&text, state)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(DomainError::external("socket table", e)),
            }
        }
        Ok(ports)
    }
}

/// Local ports of the rows in `state`. Rows look like
/// `0: 00000000:1F90 00000000:0000 0A ...` (address:port in hex, then remote, then state).
fn ports_in<'a>(table: &'a str, state: &'a str) -> impl Iterator<Item = u16> + 'a {
    table.lines().skip(1).filter_map(move |row| {
        let mut cols = row.split_whitespace().skip(1);
        let local = cols.next()?;
        let row_state = cols.nth(1)?;
        let port = local.rsplit_once(':')?.1;
        (row_state == state)
            .then(|| u16::from_str_radix(port, 16).ok())
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TCP: &str = "  sl  local_address rem_address   st
   0: 00000000:1F90 00000000:0000 0A 00000000:00000000
   1: 0100007F:0BB8 0100007F:D431 01 00000000:00000000
";

    #[tokio::test]
    async fn reads_listening_ports() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("net")).unwrap();
        std::fs::write(dir.path().join("net/tcp"), TCP).unwrap();
        std::fs::write(
            dir.path().join("net/udp"),
            "h\n 0: 00000000:0035 00000000:0000 07 0\n",
        )
        .unwrap();
        let taken = ProcHostPorts::new(dir.path()).taken().await.unwrap();
        assert_eq!(taken, BTreeSet::from([53, 8080]));
    }

    #[tokio::test]
    async fn reads_this_machine() {
        ProcHostPorts::default().taken().await.unwrap();
    }
}
