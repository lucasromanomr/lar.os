use super::*;

fn file() -> ComposeFile {
    ComposeFile::parse("services:\n  web:\n    image: nginx\n  db:\n    image: postgres\n").unwrap()
}

const ROOTS: [&str; 2] = ["/files", "/files/AppData/web"];

fn port(service: &str, container: u16, host: u16) -> PortOverride {
    PortOverride {
        service: service.into(),
        container_port: container,
        protocol: PortProtocol::Tcp,
        host_port: host,
    }
}

fn env(name: &str) -> EnvOverride {
    EnvOverride {
        service: "web".into(),
        name: name.into(),
        value: "secret".into(),
    }
}

fn volume(host: &str, container: &str) -> VolumeOverride {
    VolumeOverride {
        service: "web".into(),
        host_path: host.into(),
        container_path: container.into(),
        read_only: false,
    }
}

fn label(key: &str) -> LabelOverride {
    LabelOverride {
        service: "db".into(),
        key: key.into(),
        value: "x".into(),
    }
}

#[test]
fn accepts_ordinary_entries() {
    let o = AppOverrides {
        image_tags: vec![ImageTagOverride {
            service: "db".into(),
            tag: "16".into(),
        }],
        ports: vec![port("web", 80, 8081), port("db", 5432, 15432)],
        env: vec![env("TZ"), env("_UNDER_1")],
        volumes: vec![volume("/files/Media", "/media"), volume("/files", "/all")],
        labels: vec![label("traefik.enable"), label("org.example/x")],
    };
    assert!(o.check(&file(), &ROOTS).is_ok());
    assert!(AppOverrides::default().check(&file(), &ROOTS).is_ok());
    assert!(AppOverrides::default().is_empty() && !o.is_empty());
}

#[test]
fn rejects_unsafe_or_broken_entries() {
    let bad = [
        AppOverrides {
            ports: vec![port("ghost", 80, 8081)],
            ..Default::default()
        },
        AppOverrides {
            ports: vec![port("web", 80, 0)],
            ..Default::default()
        },
        AppOverrides {
            ports: vec![port("web", 80, 9000), port("db", 81, 9000)],
            ..Default::default()
        },
        AppOverrides {
            ports: vec![port("web", 80, 9000), port("web", 80, 9001)],
            ..Default::default()
        },
        AppOverrides {
            env: vec![env("1ABC")],
            ..Default::default()
        },
        AppOverrides {
            env: vec![env("A-B")],
            ..Default::default()
        },
        AppOverrides {
            env: vec![env("")],
            ..Default::default()
        },
        AppOverrides {
            env: vec![env("A"), env("A")],
            ..Default::default()
        },
        AppOverrides {
            env: vec![env("A"); AppOverrides::MAX_ENTRIES + 1],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/", "/x")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/etc", "/x")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/var/run/docker.sock", "/x")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/files/../etc", "/x")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/filesx", "/x")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("files/Media", "/x")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/files//a", "/x")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/files/a", "relative")],
            ..Default::default()
        },
        AppOverrides {
            volumes: vec![volume("/files/a", "/")],
            ..Default::default()
        },
        AppOverrides {
            labels: vec![label("com.docker.compose.project")],
            ..Default::default()
        },
        AppOverrides {
            labels: vec![label("lar.component")],
            ..Default::default()
        },
        AppOverrides {
            labels: vec![label("IO.LAR.managed")],
            ..Default::default()
        },
        AppOverrides {
            labels: vec![label("has space")],
            ..Default::default()
        },
    ];
    for o in bad {
        assert!(
            matches!(o.check(&file(), &ROOTS), Err(DomainError::Rule { .. })),
            "{o:?}"
        );
    }
}

#[test]
fn env_values_stay_out_of_debug_output() {
    assert!(!format!("{:?}", env("PASSWORD")).contains("secret"));
}
