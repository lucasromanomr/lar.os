//! The name, icon, ports, variables, folders and labels of `UpdateAppSettings`.

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppOverrides, AppSettings, EnvOverride, JobPhase, PortOverride, PortProtocol, VolumeOverride,
};

use super::fakes::{World, installed_store_app};
use super::{GetAppSettings, ListApps, UpdateAppSettings};

const FILE: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n";

fn world() -> (World, AppId) {
    let world = World::new(vec![]);
    world.install(installed_store_app("web"), FILE);
    (world, AppId::parse("web").unwrap())
}

fn with(overrides: AppOverrides) -> AppSettings {
    AppSettings {
        overrides,
        ..AppSettings::default()
    }
}

fn port(host: u16) -> AppOverrides {
    AppOverrides {
        ports: vec![PortOverride {
            service: "web".into(),
            container_port: 80,
            protocol: PortProtocol::Tcp,
            host_port: host,
        }],
        ..AppOverrides::default()
    }
}

#[tokio::test]
async fn name_and_icon_need_no_job_and_show_in_the_list() {
    let (world, id) = world();
    let named = AppSettings {
        display_name: Some("Site".into()),
        icon_url: Some("https://example.com/i.png".into()),
        ..AppSettings::default()
    };
    let update = UpdateAppSettings::new(world.runtime());
    assert_eq!(update.execute(&id, named).await.unwrap(), None);
    let rt = world.runtime();
    let list = ListApps::new(
        rt.repo.clone(),
        std::sync::Arc::new(super::fakes::Engine::default()),
        rt.settings,
        rt.board,
    );
    let app = &list.execute().await.unwrap().apps[0];
    assert_eq!((app.app.name.as_str(), app.custom_icon), ("Site", true));
}

#[tokio::test]
async fn applies_ports_variables_and_folders() {
    let (world, id) = world();
    let next = with(AppOverrides {
        env: vec![EnvOverride {
            service: "web".into(),
            name: "MODE".into(),
            value: "fast".into(),
        }],
        volumes: vec![VolumeOverride {
            service: "web".into(),
            host_path: "/files/AppData/web/extra".into(),
            container_path: "/extra".into(),
            read_only: false,
        }],
        ..port(9090)
    });
    let ticket = UpdateAppSettings::new(world.runtime())
        .execute(&id, next)
        .await
        .unwrap();
    assert!(ticket.is_some());
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    let running = world.compose_of("web").unwrap();
    assert!(
        running.contains("9090:80") && running.contains("MODE: fast"),
        "{running}"
    );
    assert!(running.contains("source: /files/AppData/web/extra"), "{running}");
    let view = GetAppSettings::new(world.runtime()).execute(&id).await.unwrap();
    assert_eq!(view.services, ["web"]);
    assert_eq!(view.file_services[0].service, "web");
    assert!(view.file_services[0].env.is_empty());
    assert!(view.file_services[0].binds.is_empty());
    assert_eq!(view.file_ports[0].published, 8080);
}

#[tokio::test]
async fn refuses_taken_ports_but_keeps_the_apps_own() {
    let (world, id) = world();
    world.taken(&[8080, 9090]);
    let update = UpdateAppSettings::new(world.runtime());
    let taken = update.execute(&id, with(port(9090))).await;
    assert!(
        matches!(&taken, Err(e) if e.code() == Some("app_port_in_use")),
        "{taken:?}"
    );
    assert!(update.execute(&id, with(port(8080))).await.is_ok());
}

#[tokio::test]
async fn refuses_folders_outside_the_files_and_unknown_services() {
    let (world, id) = world();
    let update = UpdateAppSettings::new(world.runtime());
    let outside = with(AppOverrides {
        volumes: vec![VolumeOverride {
            service: "web".into(),
            host_path: "/var/run/docker.sock".into(),
            container_path: "/sock".into(),
            read_only: false,
        }],
        ..AppOverrides::default()
    });
    let ghost = with(AppOverrides {
        ports: vec![PortOverride {
            service: "ghost".into(),
            ..port(9000).ports[0].clone()
        }],
        ..AppOverrides::default()
    });
    for bad in [outside, ghost] {
        assert!(matches!(
            update.execute(&id, bad).await,
            Err(DomainError::Rule { .. })
        ));
    }
}
