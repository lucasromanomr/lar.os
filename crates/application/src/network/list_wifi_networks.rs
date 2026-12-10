use std::collections::HashMap;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{NetworkControl, Ssid, WifiNetwork};

/// Use case: the networks in range, one entry per name.
#[derive(Clone)]
pub struct ListWifiNetworks {
    control: Arc<dyn NetworkControl>,
}

opaque_debug!(ListWifiNetworks);

impl ListWifiNetworks {
    pub fn new(control: Arc<dyn NetworkControl>) -> Self {
        Self { control }
    }

    /// In use first, then strongest signal, then name.
    pub async fn execute(&self) -> Result<Vec<WifiNetwork>, DomainError> {
        Ok(merge(self.control.wifi_networks().await?))
    }
}

/// One entry per SSID: the strongest access point, known or in use if any of them is.
pub(super) fn merge(access_points: Vec<WifiNetwork>) -> Vec<WifiNetwork> {
    let mut by_ssid: HashMap<Ssid, WifiNetwork> = HashMap::new();
    for ap in access_points {
        match by_ssid.get_mut(&ap.ssid) {
            None => {
                by_ssid.insert(ap.ssid.clone(), ap);
            }
            Some(best) => {
                let known = best.known || ap.known;
                let in_use = best.in_use || ap.in_use;
                if ap.signal_percent > best.signal_percent {
                    *best = ap;
                }
                best.known = known;
                best.in_use = in_use;
            }
        }
    }
    let mut list: Vec<_> = by_ssid.into_values().collect();
    list.sort_by(|a, b| {
        b.in_use
            .cmp(&a.in_use)
            .then(b.signal_percent.cmp(&a.signal_percent))
            .then_with(|| a.ssid.as_bytes().cmp(b.ssid.as_bytes()))
    });
    list
}

#[cfg(test)]
mod tests {
    use lar_domain::network::WifiSecurity;

    use super::*;
    use crate::network::fakes::ap;

    #[test]
    fn merges_access_points_and_sorts() {
        let list = merge(vec![
            ap("B", 50, WifiSecurity::WpaPersonal, false, false),
            ap("Casa", 30, WifiSecurity::WpaPersonal, true, true),
            ap("Casa", 80, WifiSecurity::WpaPersonal, false, false),
            ap("A", 50, WifiSecurity::Open, false, false),
            ap("Z", 90, WifiSecurity::Open, false, false),
        ]);
        let names: Vec<_> = list.iter().map(|n| n.ssid.to_display()).collect();
        assert_eq!(names, ["Casa", "Z", "A", "B"]);
        assert_eq!(list[0].signal_percent, 80);
        assert!(list[0].known && list[0].in_use);
    }
}
