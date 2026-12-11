//! Network traffic of a container from a Docker stats sample.

use bollard::models::ContainerStatsResponse;
use lar_domain::apps::NetworkTotals;

/// Bytes received and sent on all of the container's interfaces since it started.
/// Docker leaves `networks` out for a container on the host network or with
/// networking off: its traffic is the host's, so it is `None`, not zero.
pub(super) fn to_network(s: &ContainerStatsResponse) -> Option<NetworkTotals> {
    let interfaces = s.networks.as_ref()?;
    Some(
        interfaces
            .values()
            .fold(NetworkTotals::default(), |sum, i| NetworkTotals {
                rx_bytes: sum.rx_bytes.saturating_add(i.rx_bytes.unwrap_or(0)),
                tx_bytes: sum.tx_bytes.saturating_add(i.tx_bytes.unwrap_or(0)),
            }),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use bollard::models::ContainerNetworkStats;

    use super::*;

    fn iface(rx: u64, tx: u64) -> ContainerNetworkStats {
        ContainerNetworkStats {
            rx_bytes: Some(rx),
            tx_bytes: Some(tx),
            ..Default::default()
        }
    }

    #[test]
    fn sums_every_interface() {
        let s = ContainerStatsResponse {
            networks: Some(HashMap::from([
                ("eth0".to_owned(), iface(1_000, 200)),
                ("eth1".to_owned(), iface(24, 6)),
            ])),
            ..Default::default()
        };
        assert_eq!(
            to_network(&s),
            Some(NetworkTotals {
                rx_bytes: 1_024,
                tx_bytes: 206
            })
        );
    }

    #[test]
    fn host_network_is_unknown() {
        assert_eq!(to_network(&ContainerStatsResponse::default()), None);
    }
}
