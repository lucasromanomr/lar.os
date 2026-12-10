use serde_json::json;

use super::ComposeFile;
use crate::apps::{AppNetwork, AppSettings, RestartPolicy};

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

fn file() -> ComposeFile {
    ComposeFile::parse(FILE).unwrap()
}

#[test]
fn default_settings_change_nothing() {
    assert_eq!(file().with_settings(&AppSettings::default()), file());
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
    let out = file().with_settings(&settings);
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
    let out = file().with_settings(&AppSettings {
        network: AppNetwork::Host,
        ..AppSettings::default()
    });
    let web = &out.0["services"]["web"];
    assert_eq!(web["network_mode"], "host");
    assert!(web.get("ports").is_none());
    assert!(out.0["services"]["db"].get("networks").is_none());
}

#[test]
fn shared_network_keeps_the_others() {
    let out = file().with_settings(&AppSettings {
        network: AppNetwork::Shared,
        ..AppSettings::default()
    });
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
        out.with_settings(&AppSettings {
            network: AppNetwork::Shared,
            ..AppSettings::default()
        }),
        out
    );
}
