use super::super::fakes::{World, store_app};
use super::*;

const FILE: &str = "services:\n  web:\n    image: nginx:1\n    ports: ['8080:80']\n    volumes: ['/DATA/AppData/$AppID:/data']\n";

fn id() -> AppId {
    AppId::parse("web").unwrap()
}

#[tokio::test]
async fn a_slow_interface_keeps_the_app_and_its_data() {
    let key = "laros--web";
    let world = World::new(vec![store_app(key, FILE)]);
    InstallStoreApp::new(world.runtime())
        .execute(
            &AppId::parse(key).unwrap(),
            &BTreeMap::from([(8080, 9090)]),
            vec![],
            None,
        )
        .await
        .unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    let saved = world.saved(key).unwrap();
    assert_eq!(saved.selection_endpoint().unwrap().port, 9090);
    assert!(world.compose_of(key).is_some());
    assert!(world.last_log().iter().any(|line| line.contains("not ready")));
}

#[tokio::test]
async fn installs_with_moved_ports_and_data_root() {
    let world = World::new(vec![store_app("web", FILE)]);
    world.taken(&[8080]);
    let install = InstallStoreApp::new(world.runtime());
    let err = install
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("app_port_in_use"));

    install
        .execute(&id(), &BTreeMap::from([(8080, 9090)]), Vec::new(), None)
        .await
        .unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    let saved = world.saved("web").unwrap();
    assert_eq!(saved.web_port, Some(9090));
    let yaml = world.compose_of("web").unwrap();
    assert!(
        yaml.contains("9090:80") && yaml.contains("/files/AppData/web:/data"),
        "{yaml}"
    );
    assert_eq!(world.calls(), ["pull nginx:1", "up lar-web"]);
    let job = world.last_job();
    assert_eq!(
        (job.label.name.as_str(), job.label.icon.as_deref()),
        ("WEB", Some("https://example.com/i.png"))
    );
    assert_eq!(
        world.last_log(),
        [
            "Install of WEB started",
            "downloading nginx:1 (1 of 1)",
            "Pulled nginx:1 (10 B)",
            "starting containers",
            "Container lar-web-web-1  Started",
            "Done"
        ]
    );
    let again = install
        .execute(&id(), &BTreeMap::from([(8080, 9091)]), Vec::new(), None)
        .await
        .unwrap_err();
    assert_eq!(again.code(), Some("app_already_installed"));
}

#[tokio::test]
async fn failed_install_cleans_up_but_keeps_existing_data() {
    let world = World::new(vec![store_app("web", FILE)]);
    world.fail_up();
    world.data_exists("web");
    InstallStoreApp::new(world.runtime())
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap();
    world.settle().await;
    let job = world.last_job();
    assert_eq!(job.phase, JobPhase::Failed);
    assert!(world.saved("web").is_none());
    assert_eq!(
        world.calls(),
        ["pull nginx:1", "up lar-web", "down lar-web", "remove-app web"]
    );
    let log = world.last_log();
    assert!(log.iter().any(|l| l.starts_with("The install failed")), "{log:?}");
    // The containers' own output is kept before the cleanup removes them.
    let said = log
        .iter()
        .position(|l| l == "[web] hello")
        .expect("container output");
    let cleaned = log
        .iter()
        .position(|l| l.starts_with("The install failed"))
        .unwrap();
    assert!(said < cleaned, "{log:?}");
    assert_eq!(
        log.last().map(String::as_str),
        Some("Failed: docker compose failed: container is unhealthy")
    );
}

#[tokio::test]
async fn refuses_other_processors() {
    let mut app = store_app("web", FILE);
    app.architectures = vec!["riscv".into()];
    let world = World::new(vec![app]);
    let err = InstallStoreApp::new(world.runtime())
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("app_arch_unsupported"));
}

#[tokio::test]
async fn refuses_an_incompatible_sidecar_before_saving_settings_or_pulling() {
    let compose = format!("{FILE}  worker:\n    image: example/worker:1\n");
    let world = World::new(vec![store_app("web", &compose)]);
    world.registry_platforms("nginx:1", &["linux/amd64", "linux/arm64"]);
    world.registry_platforms("example/worker:1", &["linux/amd64", "windows/arm64"]);
    let rt = world.runtime();
    let err = InstallStoreApp::new(rt.clone())
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        DomainError::Rule { code: "app_image_platform_unsupported", params, .. }
            if params == [("image", "example/worker:1".to_owned()), ("platform", "linux/arm64".to_owned())]
    ));
    world.settle().await;
    assert!(world.calls().is_empty());

    let mut rt = rt;
    std::sync::Arc::make_mut(&mut rt.defaults).arch = "amd64".into();
    InstallStoreApp::new(rt)
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
}

#[tokio::test]
async fn refuses_an_explicit_platform_that_differs_from_the_host() {
    let compose = format!("{FILE}    platform: linux/amd64\n");
    let world = World::new(vec![store_app("web", &compose)]);
    world.registry_platforms("nginx:1", &["linux/amd64", "linux/arm64"]);
    let err = InstallStoreApp::new(world.runtime())
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("app_image_platform_unsupported"));
}

#[tokio::test]
async fn checks_the_downloaded_image_when_the_registry_did_not_report_a_platform() {
    let world = World::new(vec![store_app("web", FILE)]);
    world.downloaded_platform("nginx:1", "linux/amd64");
    InstallStoreApp::new(world.runtime())
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap();
    world.settle().await;
    let job = world.last_job();
    assert_eq!(job.phase, JobPhase::Failed);
    assert_eq!(job.error_code, Some("app_image_platform_unsupported"));
    assert!(!world.calls().iter().any(|call| call.starts_with("up ")));
    assert!(world.saved("web").is_none());
}

#[tokio::test]
async fn keeps_the_catalogs_web_scheme() {
    let mut app = store_app("web", FILE);
    app.web_scheme = lar_domain::apps::WebScheme::Https;
    let world = World::new(vec![app]);
    InstallStoreApp::new(world.runtime())
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap();
    world.settle().await;
    assert_eq!(
        world.saved("web").unwrap().web_scheme,
        lar_domain::apps::WebScheme::Https
    );
}

#[tokio::test]
async fn starts_with_the_users_variables_and_generated_secrets() {
    let file =
        "services:\n  web:\n    image: x:1\n    environment: {TOKEN: '', JWT_SECRET: '', LEVEL: info}\n";
    let world = World::new(vec![store_app("web", file)]);
    let install = InstallStoreApp::new(world.runtime());
    let env = |name: &str, value: &str| EnvOverride {
        service: "web".into(),
        name: name.into(),
        value: value.into(),
    };
    let bad = install
        .execute(&id(), &BTreeMap::new(), vec![env("1X", "a")], None)
        .await
        .unwrap_err();
    assert_eq!(bad.code(), Some("app_env_name_invalid"));
    install
        .execute(&id(), &BTreeMap::new(), vec![env("TOKEN", "abc")], None)
        .await
        .unwrap();
    world.settle().await;
    let saved = world.runtime().settings.get(&id()).await.unwrap().overrides.env;
    assert_eq!(
        saved,
        [env("TOKEN", "abc"), env("JWT_SECRET", "generated-secret")]
    );
    let yaml = world.compose_of("web").unwrap();
    assert!(
        yaml.contains("TOKEN: abc") && yaml.contains("JWT_SECRET: generated-secret"),
        "{yaml}"
    );
}

#[tokio::test]
async fn a_failed_install_forgets_the_variables() {
    let file = "services:\n  web:\n    image: x:1\n    environment: {JWT_SECRET: ''}\n";
    let world = World::new(vec![store_app("web", file)]);
    world.fail_up();
    InstallStoreApp::new(world.runtime())
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap();
    world.settle().await;
    assert_eq!(
        world.runtime().settings.get(&id()).await.unwrap(),
        Default::default()
    );
}

#[tokio::test]
async fn elevated_apps_need_the_users_approval() {
    let file = "services:\n  web:\n    image: frigate:1\n    privileged: true\n    devices: ['/dev/dri']\n";
    let world = World::new(vec![store_app("web", file)]);
    let install = InstallStoreApp::new(world.runtime());
    let err = install
        .execute(&id(), &BTreeMap::new(), Vec::new(), None)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("app_permissions_unapproved"));
    let partial = Permissions {
        privileged: true,
        ..Permissions::default()
    };
    let err = install
        .execute(&id(), &BTreeMap::new(), Vec::new(), Some(&partial))
        .await
        .unwrap_err();
    assert_eq!(
        err.code(),
        Some("app_permissions_unapproved"),
        "devices not approved"
    );
    let all = Permissions {
        devices: vec!["/dev/dri".into()],
        ..partial
    };
    install
        .execute(&id(), &BTreeMap::new(), Vec::new(), Some(&all))
        .await
        .unwrap();
    world.settle().await;
    assert_eq!(world.last_job().phase, JobPhase::Done);
    let base = world.runtime().files.read_base(&id()).await.unwrap().unwrap();
    assert_eq!(
        world.approval_of("web"),
        Some(lar_domain::apps::ComposeDigest::of(&base).as_str().to_owned())
    );
}

#[tokio::test]
async fn library_is_saved_as_a_removable_read_only_override() {
    let world = World::new(vec![store_app("web", FILE)]);
    let install = InstallStoreApp::new(world.runtime());
    let mut library = AppLibrary {
        service: "old".into(),
        folder: lar_domain::files::RelativePath::parse("Family/Music").unwrap(),
        writable: false,
    };
    let err = install
        .execute_with_library(&id(), &BTreeMap::new(), vec![], None, Some(library.clone()))
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("app_library_changed"));
    library.service = "web".into();
    install
        .execute_with_library(&id(), &BTreeMap::new(), vec![], None, Some(library))
        .await
        .unwrap();
    world.settle().await;
    let data = world.runtime().settings.get(&id()).await.unwrap();
    assert!(data.overrides.volumes[0].read_only);
    let mounts = ComposeFile::parse(&world.compose_of("web").unwrap())
        .unwrap()
        .bind_sources();
    assert!(mounts.iter().any(|path| path == "/files/Family/Music"));
}
