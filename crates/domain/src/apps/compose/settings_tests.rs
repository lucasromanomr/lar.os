use serde_json::json;

use super::ComposeFile;
use crate::apps::{AppNetwork, AppSettings, GpuDevices, GpuMode, ImagePolicy, ImageRef, RestartPolicy};

const FILE: &str = "services:
  web:
    image: nginx
    restart: always
    ports: ['8080:80']
    volumes:
      - /DATA/Media:/media
      - /DATA/Docs:/docs:rw,z
      - {type: bind, source: /DATA/Books, target: /books}
      - cache:/cache
    deploy: {resources: {limits: {memory: 1g, cpus: '1'}}}
  db:
    image: postgres
    networks: [back]
networks:
  back: {}
";

fn gpu() -> GpuDevices {
    GpuDevices {
        render_nodes: vec!["/dev/dri/renderD128".into()],
        video_devices: vec!["/dev/video10".into()],
        groups: vec![44, 993],
        nvidia: false,
    }
}

fn file() -> ComposeFile {
    ComposeFile::parse(FILE).unwrap()
}

#[test]
fn default_settings_change_nothing() {
    assert_eq!(file().with_settings(&AppSettings::default(), &gpu()), file());
}

#[test]
fn lists_bind_sources() {
    assert_eq!(
        file().bind_sources(),
        ["/DATA/Media", "/DATA/Docs", "/DATA/Books"]
    );
}

#[test]
fn restart_memory_and_read_only() {
    let settings = AppSettings {
        restart: Some(RestartPolicy::OnFailure),
        memory_mib: Some(256),
        read_only: vec!["/DATA/Docs".into(), "/DATA/Books".into()],
        ..AppSettings::default()
    };
    let out = file().with_settings(&settings, &gpu());
    let web = &out.0["services"]["web"];
    assert_eq!(web["restart"], "on-failure");
    assert_eq!(out.0["services"]["db"]["mem_limit"], "256m");
    assert_eq!(web["deploy"]["resources"]["limits"], json!({"cpus": "1"}));
    assert_eq!(web["volumes"][0], "/DATA/Media:/media");
    assert_eq!(web["volumes"][1], "/DATA/Docs:/docs:ro,z");
    assert_eq!(web["volumes"][2]["read_only"], true);
    assert_eq!(web["volumes"][3], "cache:/cache");
}

#[test]
fn host_network_drops_ports_and_networks() {
    let out = file().with_settings(
        &AppSettings {
            network: AppNetwork::Host,
            ..AppSettings::default()
        },
        &gpu(),
    );
    let web = &out.0["services"]["web"];
    assert_eq!(web["network_mode"], "host");
    assert!(web.get("ports").is_none());
    assert!(out.0["services"]["db"].get("networks").is_none());
}

#[test]
fn shared_network_keeps_the_others() {
    let out = file().with_settings(
        &AppSettings {
            network: AppNetwork::Shared,
            ..AppSettings::default()
        },
        &gpu(),
    );
    assert_eq!(
        out.0["services"]["web"]["networks"],
        json!(["default", "lar-shared"])
    );
    assert_eq!(out.0["services"]["db"]["networks"], json!(["back", "lar-shared"]));
    assert_eq!(
        out.0["networks"]["lar-shared"],
        json!({"external": true, "name": "lar-shared"})
    );
    assert_eq!(
        out.with_settings(
            &AppSettings {
                network: AppNetwork::Shared,
                ..AppSettings::default()
            },
            &gpu()
        ),
        out
    );
}

#[test]
fn gpu_auto_adds_devices_groups_or_nvidia() {
    let auto = AppSettings {
        gpu: GpuMode::Auto,
        ..AppSettings::default()
    };
    let out = file().with_settings(&auto, &gpu());
    let web = &out.0["services"]["web"];
    assert_eq!(
        web["devices"],
        json!([
            "/dev/dri/renderD128:/dev/dri/renderD128",
            "/dev/video10:/dev/video10"
        ])
    );
    assert_eq!(web["group_add"], json!(["44", "993"]));
    assert_eq!(
        out.with_settings(&auto, &gpu()),
        out,
        "applying twice adds nothing"
    );
    let nvidia = GpuDevices {
        nvidia: true,
        ..GpuDevices::default()
    };
    let out = file().with_settings(&auto, &nvidia);
    let reserved = &out.0["services"]["db"]["deploy"]["resources"]["reservations"]["devices"];
    assert_eq!(
        reserved,
        &json!([{"driver": "nvidia", "count": "all", "capabilities": ["gpu"]}])
    );
    assert_eq!(
        file().with_settings(&AppSettings::default(), &nvidia),
        file(),
        "off by default"
    );
}

#[test]
fn pinning_runs_the_digest_and_following_runs_the_tag() {
    let pins = std::collections::BTreeMap::from([
        ("web".to_owned(), ImageRef::parse("nginx@sha256:aa")),
        ("db".to_owned(), ImageRef::parse("postgres:16@sha256:bb")),
    ]);
    let pinned = AppSettings {
        image_policy: ImagePolicy::Pinned(pins),
        ..AppSettings::default()
    };
    let out = file().with_settings(&pinned, &gpu());
    let images: Vec<String> = out.images().into_iter().map(|(_, i)| i.to_string()).collect();
    assert_eq!(
        images,
        ["nginx@sha256:aa", "postgres"],
        "a pin for another tag is ignored"
    );
    assert_eq!(file().with_settings(&AppSettings::default(), &gpu()), file());
}
