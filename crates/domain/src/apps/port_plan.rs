//! Choosing host ports for an app so it never clashes with what already runs.

use std::collections::{BTreeMap, BTreeSet};

use super::ServicePort;
use crate::DomainError;

/// A port the app wants that something else already uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortConflict {
    pub port: u16,
    /// A free port to use instead, when one exists.
    pub suggestion: Option<u16>,
}

/// Host ports an install will publish.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PortPlan {
    /// Only the ports that move: port in the file → chosen port.
    pub moves: BTreeMap<u16, u16>,
    /// Chosen ports already in use. Installing needs this to be empty.
    pub conflicts: Vec<PortConflict>,
}

impl PortPlan {
    /// Fails with `Conflict` naming each clash and a free port to try.
    pub fn require_free(self) -> Result<Self, DomainError> {
        if self.conflicts.is_empty() {
            return Ok(self);
        }
        let hints: Vec<String> = self
            .conflicts
            .iter()
            .map(|c| match c.suggestion {
                Some(free) => format!("port {} is already in use, try {free}", c.port),
                None => format!("port {} is already in use", c.port),
            })
            .collect();
        let message = hints.join("; ");
        Err(match self.conflicts.as_slice() {
            [
                PortConflict {
                    port,
                    suggestion: Some(free),
                },
            ] => DomainError::conflict("app_port_in_use", message)
                .with("port", port)
                .with("suggestion", free),
            all => {
                let ports: Vec<String> = all.iter().map(|c| c.port.to_string()).collect();
                DomainError::conflict("app_ports_in_use", message).with("ports", ports.join(", "))
            }
        })
    }

    /// Where `port` (as written in the file) ends up.
    pub fn final_port(&self, port: u16) -> u16 {
        self.moves.get(&port).copied().unwrap_or(port)
    }
}

/// Chooses host ports for `wanted`: the file's own, except where the user
/// asked for another (`overrides`, keyed by the file's port). Ports in `taken`
/// become conflicts with a suggested free port.
pub fn plan_ports(
    wanted: &[ServicePort],
    taken: &BTreeSet<u16>,
    overrides: &BTreeMap<u16, u16>,
) -> Result<PortPlan, DomainError> {
    let published: BTreeSet<u16> = wanted.iter().map(|p| p.published).collect();
    if let Some(unknown) = overrides.keys().find(|p| !published.contains(p)) {
        let message = format!("the app does not publish port {unknown}");
        return Err(DomainError::invalid("app_port_not_published", message).with("port", unknown));
    }
    if overrides.values().any(|&p| p == 0) {
        return Err(DomainError::invalid(
            "app_port_zero",
            "port 0 cannot be published",
        ));
    }
    let chosen = |p: u16| overrides.get(&p).copied().unwrap_or(p);
    let finals: BTreeSet<u16> = published.iter().map(|&p| chosen(p)).collect();
    if finals.len() < published.len() {
        return Err(DomainError::invalid(
            "app_ports_share_host_port",
            "two ports of the app cannot share one host port",
        ));
    }
    let mut busy: BTreeSet<u16> = taken.union(&finals).copied().collect();
    let conflicts = finals
        .iter()
        .filter(|p| taken.contains(p))
        .map(|&port| {
            let suggestion = free_port_after(port, &busy);
            busy.extend(suggestion);
            PortConflict { port, suggestion }
        })
        .collect();
    let moves = published
        .iter()
        .filter(|&&p| chosen(p) != p)
        .map(|&p| (p, chosen(p)))
        .collect();
    Ok(PortPlan { moves, conflicts })
}

/// Ports to move in a fresh copy of an app's file so it publishes what the
/// installed copy publishes: matched by service, container port and protocol.
pub fn carry_ports(installed: &[ServicePort], fresh: &[ServicePort]) -> BTreeMap<u16, u16> {
    fresh
        .iter()
        .filter_map(|f| {
            let same = installed
                .iter()
                .find(|i| i.service == f.service && i.target == f.target && i.protocol == f.protocol)?;
            (same.published != f.published).then_some((f.published, same.published))
        })
        .collect()
}

/// The first port above `port` that is not `busy`, wrapping to 1024 after 65535.
fn free_port_after(port: u16, busy: &BTreeSet<u16>) -> Option<u16> {
    (u32::from(port) + 1..=u32::from(u16::MAX))
        .filter_map(|p| u16::try_from(p).ok())
        .chain(1024..port)
        .find(|p| !busy.contains(p))
}

#[cfg(test)]
mod tests {
    use super::super::PortProtocol;
    use super::*;

    fn ports(list: &[(u16, u16)]) -> Vec<ServicePort> {
        list.iter()
            .map(|&(published, target)| ServicePort {
                service: "web".into(),
                published,
                target,
                protocol: PortProtocol::Tcp,
            })
            .collect()
    }

    fn set(p: &[u16]) -> BTreeSet<u16> {
        p.iter().copied().collect()
    }

    #[test]
    fn keeps_free_ports() {
        let plan = plan_ports(&ports(&[(8080, 80)]), &set(&[3000]), &BTreeMap::new()).unwrap();
        assert_eq!(plan, PortPlan::default());
        assert_eq!(plan.final_port(8080), 8080);
    }

    #[test]
    fn suggestions_skip_each_other_and_the_app() {
        let plan = plan_ports(
            &ports(&[(8080, 1), (8081, 2), (8082, 3)]),
            &set(&[8080, 8081]),
            &BTreeMap::new(),
        )
        .unwrap();
        let hints: Vec<_> = plan.conflicts.iter().map(|c| (c.port, c.suggestion)).collect();
        assert_eq!(hints, [(8080, Some(8083)), (8081, Some(8084))]);
        let err = plan.require_free().unwrap_err();
        assert_eq!(
            err.to_string(),
            "port 8080 is already in use, try 8083; port 8081 is already in use, try 8084"
        );
        assert!(matches!(
            err,
            DomainError::Rule { code: "app_ports_in_use", kind: crate::RuleKind::Conflict, params, .. }
                if params == [("ports", "8080, 8081".to_owned())]
        ));
        let one = PortPlan {
            moves: BTreeMap::new(),
            conflicts: vec![PortConflict {
                port: 80,
                suggestion: Some(81),
            }],
        };
        assert!(matches!(
            one.require_free().unwrap_err(),
            DomainError::Rule { code: "app_port_in_use", params, .. }
                if params == [("port", "80".to_owned()), ("suggestion", "81".to_owned())]
        ));
    }

    #[test]
    fn overrides_move_ports() {
        let plan = plan_ports(
            &ports(&[(8080, 80)]),
            &set(&[8080]),
            &BTreeMap::from([(8080, 8090)]),
        )
        .unwrap();
        assert_eq!(plan.moves, BTreeMap::from([(8080, 8090)]));
        assert!(plan.conflicts.is_empty());
        assert_eq!(plan.final_port(8080), 8090);
    }

    #[test]
    fn rejects_bad_overrides() {
        let wanted = ports(&[(8080, 1), (9000, 2)]);
        for o in [
            BTreeMap::from([(7000, 7001)]),
            BTreeMap::from([(8080, 0)]),
            BTreeMap::from([(8080, 9000)]),
        ] {
            assert!(
                matches!(
                    plan_ports(&wanted, &BTreeSet::new(), &o),
                    Err(DomainError::Rule {
                        kind: crate::RuleKind::Invalid,
                        ..
                    })
                ),
                "{o:?}"
            );
        }
    }

    #[test]
    fn free_port_wraps_around() {
        assert_eq!(free_port_after(u16::MAX, &set(&[1024])), Some(1025));
    }

    #[test]
    fn carries_installed_ports_into_a_new_version() {
        let installed = ports(&[(18080, 80), (9000, 90)]);
        let fresh = ports(&[(8080, 80), (9000, 90), (7000, 70)]);
        assert_eq!(carry_ports(&installed, &fresh), BTreeMap::from([(8080, 18080)]));
    }
}
