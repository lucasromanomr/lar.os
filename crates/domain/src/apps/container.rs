/// Lifecycle state of one container, as Docker reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerState {
    Created,
    Running,
    Paused,
    Restarting,
    Exited,
    Removing,
    Dead,
}

impl ContainerState {
    pub fn is_running(self) -> bool {
        matches!(self, Self::Running)
    }
}

/// A port the host forwards to a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedPort {
    pub host_port: u16,
    pub container_port: u16,
    /// `tcp`, `udp` or `sctp`.
    pub protocol: String,
}

/// One container, ours or not.
#[derive(Debug, Clone, PartialEq)]
pub struct AppContainer {
    pub id: String,
    /// Name without Docker's leading slash.
    pub name: String,
    /// Compose project label, when Compose created it.
    pub project: Option<String>,
    /// Compose service label, when Compose created it.
    pub service: Option<String>,
    pub image: String,
    pub state: ContainerState,
    /// Docker's human text, e.g. "Up 3 hours (healthy)".
    pub status: String,
    pub ports: Vec<PublishedPort>,
}

/// Resource use of one container at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ContainerStats {
    /// Share of one CPU core × 100, so 4 busy cores read 400.
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    /// Memory ceiling Docker applies (the host total when no limit is set).
    pub memory_limit_bytes: u64,
    /// Bytes moved since the container started; `None` when it has no network of
    /// its own (host network or networking off), so its traffic can't be told apart.
    pub network: Option<NetworkTotals>,
}

/// Bytes a container received and sent since it started. The counters restart at
/// zero when the container restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetworkTotals {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

impl NetworkTotals {
    /// Adds up the totals that are known; `None` when none is.
    pub fn sum(items: impl IntoIterator<Item = Option<Self>>) -> Option<Self> {
        items.into_iter().flatten().reduce(|a, b| Self {
            rx_bytes: a.rx_bytes.saturating_add(b.rx_bytes),
            tx_bytes: a.tx_bytes.saturating_add(b.tx_bytes),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_sum_skips_unknown_totals() {
        let a = NetworkTotals {
            rx_bytes: 10,
            tx_bytes: 1,
        };
        let b = NetworkTotals {
            rx_bytes: 5,
            tx_bytes: 2,
        };
        assert_eq!(
            NetworkTotals::sum([Some(a), None, Some(b)]),
            Some(NetworkTotals {
                rx_bytes: 15,
                tx_bytes: 3
            })
        );
        assert_eq!(NetworkTotals::sum([None, None]), None);
    }
}
