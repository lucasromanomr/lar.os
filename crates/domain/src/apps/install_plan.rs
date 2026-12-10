use std::collections::{BTreeMap, BTreeSet};

use super::AppId;
use crate::DomainError;
use crate::store::StoreApp;

/// Facts about this server that every install needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallDefaults {
    /// Docker platform name of this machine (`arm64` on the Pi).
    pub arch: String,
    pub puid: u32,
    pub pgid: u32,
    /// IANA time zone of the server, such as `America/Sao_Paulo`.
    pub tz: String,
    /// Host ports apps may never publish (Lar's own).
    pub reserved_ports: Vec<u16>,
}

/// How to turn a store compose file into the one Lar runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSettings {
    /// Variables to fill in where the file says `$Name` or `${Name}`.
    pub vars: Vec<(String, String)>,
    /// Published host port in the store file → the port to publish instead.
    pub ports: BTreeMap<u16, u16>,
}

impl InstallDefaults {
    pub fn render_settings(&self, app: &AppId, ports: BTreeMap<u16, u16>) -> RenderSettings {
        RenderSettings {
            vars: vec![
                ("AppID".into(), app.as_str().into()),
                ("PUID".into(), self.puid.to_string()),
                ("PGID".into(), self.pgid.to_string()),
                ("TZ".into(), self.tz.clone()),
            ],
            ports,
        }
    }
}

/// Host ports an install will publish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortPlan {
    /// Only the ports that move: store port → chosen port.
    pub ports: BTreeMap<u16, u16>,
    /// Where the web page ends up.
    pub web_port: Option<u16>,
}

/// Chooses the host ports for `app`: the store's own, except where the user
/// asked for another (`overrides`, keyed by the store's port). Fails with
/// `Conflict` naming a free port when a chosen port is `taken`.
pub fn plan_ports(
    app: &StoreApp,
    taken: &BTreeSet<u16>,
    overrides: &BTreeMap<u16, u16>,
) -> Result<PortPlan, DomainError> {
    let published: BTreeSet<u16> = app.ports.iter().map(|p| p.published).collect();
    if let Some(unknown) = overrides.keys().find(|p| !published.contains(p)) {
        return Err(DomainError::Invalid(format!(
            "{} does not publish port {unknown}",
            app.name
        )));
    }
    if overrides.values().any(|&p| p == 0) {
        return Err(DomainError::Invalid("port 0 cannot be published".into()));
    }
    let chosen = |p: u16| overrides.get(&p).copied().unwrap_or(p);
    let finals: BTreeSet<u16> = published.iter().map(|&p| chosen(p)).collect();
    if finals.len() < published.len() {
        return Err(DomainError::Invalid(
            "two ports of the app cannot share one host port".into(),
        ));
    }

    let mut busy: BTreeSet<u16> = taken.union(&finals).copied().collect();
    let mut clashes = Vec::new();
    for &port in finals.iter().filter(|p| taken.contains(p)) {
        let hint = match free_port_after(port, &busy) {
            Some(free) => {
                busy.insert(free);
                format!("port {port} is already in use, try {free}")
            }
            None => format!("port {port} is already in use"),
        };
        clashes.push(hint);
    }
    if !clashes.is_empty() {
        return Err(DomainError::Conflict(clashes.join("; ")));
    }

    Ok(PortPlan {
        ports: published
            .iter()
            .filter(|&&p| chosen(p) != p)
            .map(|&p| (p, chosen(p)))
            .collect(),
        web_port: app.web_port.map(chosen),
    })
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
    use super::*;
    use crate::store::{PortProtocol, ServicePort};

    fn app(ports: &[u16], web: Option<u16>) -> StoreApp {
        let mut app = crate::store::store_app::tests::app("speed");
        app.web_port = web;
        app.ports = ports
            .iter()
            .map(|&p| ServicePort {
                service: "web".into(),
                published: p,
                target: 80,
                protocol: PortProtocol::Tcp,
            })
            .collect();
        app
    }

    fn set(ports: &[u16]) -> BTreeSet<u16> {
        ports.iter().copied().collect()
    }

    #[test]
    fn keeps_store_ports_when_free() {
        let plan = plan_ports(&app(&[8080, 9000], Some(8080)), &set(&[3000]), &BTreeMap::new()).unwrap();
        assert!(plan.ports.is_empty());
        assert_eq!(plan.web_port, Some(8080));
    }

    #[test]
    fn conflict_suggests_the_next_free_port() {
        let err = plan_ports(&app(&[8080], None), &set(&[8080, 8081]), &BTreeMap::new()).unwrap_err();
        match err {
            DomainError::Conflict(msg) => assert_eq!(msg, "port 8080 is already in use, try 8082"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn suggestions_do_not_collide_with_each_other_or_the_app() {
        let err = plan_ports(
            &app(&[8080, 8081, 8082], None),
            &set(&[8080, 8081]),
            &BTreeMap::new(),
        )
        .unwrap_err();
        let DomainError::Conflict(msg) = err else { panic!() };
        assert_eq!(
            msg,
            "port 8080 is already in use, try 8083; port 8081 is already in use, try 8084"
        );
    }

    #[test]
    fn overrides_move_ports_and_the_web_page() {
        let overrides = BTreeMap::from([(8080, 8090)]);
        let plan = plan_ports(&app(&[8080, 9000], Some(8080)), &set(&[8080]), &overrides).unwrap();
        assert_eq!(plan.ports, BTreeMap::from([(8080, 8090)]));
        assert_eq!(plan.web_port, Some(8090));
    }

    #[test]
    fn rejects_bad_overrides() {
        let a = app(&[8080, 9000], None);
        for overrides in [
            BTreeMap::from([(7000, 7001)]),
            BTreeMap::from([(8080, 0)]),
            BTreeMap::from([(8080, 9000)]),
        ] {
            let err = plan_ports(&a, &BTreeSet::new(), &overrides).unwrap_err();
            assert!(matches!(err, DomainError::Invalid(_)), "{overrides:?}");
        }
    }

    #[test]
    fn free_port_wraps_around() {
        assert_eq!(free_port_after(u16::MAX, &set(&[1024])), Some(1025));
    }

    #[test]
    fn render_settings_name_the_app_and_owner() {
        let defaults = InstallDefaults {
            arch: "arm64".into(),
            puid: 1000,
            pgid: 1000,
            tz: "UTC".into(),
            reserved_ports: vec![],
        };
        let s = defaults.render_settings(&AppId::parse("x").unwrap(), BTreeMap::new());
        assert!(s.vars.contains(&("AppID".into(), "x".into())));
        assert!(s.vars.contains(&("TZ".into(), "UTC".into())));
    }
}
