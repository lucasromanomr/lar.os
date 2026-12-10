use serde_json::json;

use super::ComposeFile;
use crate::apps::{
    AppNetwork, AppOverrides, AppSettings, EnvOverride, GpuDevices, LabelOverride, PortOverride,
    PortProtocol, VolumeOverride,
};

const FILE: &str = "services:
  web:
    image: nginx
    ports: ['127.0.0.1:8080:80', {target: 443, published: 8443}, '53:53/udp']
    environment: {TZ: UTC}
    labels: ['keep=1', 'swap=old']
  db:
    image: postgres
    environment: ['POSTGRES_USER=app']
";

fn render(o: AppOverrides) -> serde_json::Value {
    let settings = AppSettings {
        overrides: o,
        ..AppSettings::default()
    };
    ComposeFile::parse(FILE)
        .unwrap()
        .with_settings(&settings, &GpuDevices::default())
        .0
}

fn port(service: &str, target: u16, protocol: PortProtocol, host: u16) -> PortOverride {
    PortOverride {
        service: service.into(),
        container_port: target,
        protocol,
        host_port: host,
    }
}

#[test]
fn moves_and_adds_published_ports() {
    let f = render(AppOverrides {
        ports: vec![
            port("web", 80, PortProtocol::Tcp, 9080),
            port("web", 443, PortProtocol::Tcp, 9443),
            port("web", 53, PortProtocol::Udp, 5353),
            port("db", 5432, PortProtocol::Tcp, 15432),
        ],
        ..AppOverrides::default()
    });
    assert_eq!(
        f["services"]["web"]["ports"],
        json!(["127.0.0.1:9080:80", {"target": 443, "published": "9443"}, "5353:53/udp"])
    );
    assert_eq!(f["services"]["db"]["ports"], json!(["15432:5432/tcp"]));
}

#[test]
fn sets_variables_and_labels_in_both_forms_escaping_dollars() {
    let env = |service: &str, name: &str, value: &str| EnvOverride {
        service: service.into(),
        name: name.into(),
        value: value.into(),
    };
    let f = render(AppOverrides {
        env: vec![
            env("web", "TZ", "Europe/Lisbon"),
            env("db", "POSTGRES_USER", "p$ss"),
        ],
        labels: vec![LabelOverride {
            service: "web".into(),
            key: "swap".into(),
            value: "new".into(),
        }],
        ..AppOverrides::default()
    });
    assert_eq!(
        f["services"]["web"]["environment"],
        json!({"TZ": "Europe/Lisbon"})
    );
    assert_eq!(f["services"]["db"]["environment"], json!(["POSTGRES_USER=p$$ss"]));
    assert_eq!(f["services"]["web"]["labels"], json!(["keep=1", "swap=new"]));
}

#[test]
fn adds_bind_mounts() {
    let f = render(AppOverrides {
        volumes: vec![VolumeOverride {
            service: "db".into(),
            host_path: "/files/Backups".into(),
            container_path: "/backups".into(),
            read_only: true,
        }],
        ..AppOverrides::default()
    });
    assert_eq!(
        f["services"]["db"]["volumes"],
        json!([{"type": "bind", "source": "/files/Backups", "target": "/backups", "read_only": true}])
    );
}

#[test]
fn host_network_still_drops_ports_and_clashes_are_found() {
    let settings = AppSettings {
        network: AppNetwork::Host,
        overrides: AppOverrides {
            ports: vec![port("web", 80, PortProtocol::Tcp, 9080)],
            ..AppOverrides::default()
        },
        ..AppSettings::default()
    };
    let file = ComposeFile::parse(FILE).unwrap();
    assert!(file.with_settings(&settings, &GpuDevices::default()).0["services"]["web"]["ports"].is_null());
    assert_eq!(file.clashing_port(), None);
    let clash = AppSettings {
        overrides: AppOverrides {
            ports: vec![port("db", 5432, PortProtocol::Tcp, 8080)],
            ..AppOverrides::default()
        },
        ..AppSettings::default()
    };
    assert_eq!(
        file.with_settings(&clash, &GpuDevices::default()).clashing_port(),
        Some(8080)
    );
}
