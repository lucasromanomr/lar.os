use super::*;
use lar_domain::apps::{ComposeFile, InstallDefaults};

#[test]
fn selection_renders_on_both_platforms_without_host_access_or_unresolved_variables() {
    let apps = apps().unwrap();
    assert_eq!(apps.len(), 65);
    for app in apps.into_iter().take(5) {
        assert!(!app.asks_for_system_access(), "{}", app.id);
        assert_eq!(app.screenshots.len(), 2);
        for text in [&app.notes, &app.description, &app.tagline] {
            assert!(!text.en.is_empty() && text.pt_br.as_ref().is_some_and(|s| !s.is_empty()));
        }
        for arch in ["amd64", "arm64"] {
            assert!(app.supports(arch));
            let defaults = InstallDefaults {
                arch: arch.into(),
                puid: 1000,
                pgid: 1000,
                tz: "UTC".into(),
                files_root: "/srv/files".into(),
            };
            let file =
                ComposeFile::render(&app.compose, &defaults.store_render(&app.id, BTreeMap::new())).unwrap();
            let check = readiness(&app.main_service).unwrap();
            assert!(
                file.published_ports()
                    .iter()
                    .any(|port| port.service == app.main_service && port.target == check.target)
            );
            assert!(
                check
                    .redirects
                    .iter()
                    .all(|path| path.starts_with('/') && !path.starts_with("//"))
            );
            let yaml = file.to_yaml().unwrap();
            assert!(!yaml.contains('$'));
            assert_eq!(file.services().count(), 1);
            assert_eq!(file.services().next().unwrap().0, app.main_service);
            assert_eq!(file.published_ports().len(), 1);
            assert_eq!(Some(file.published_ports()[0].published), app.web_port);
            if app.compose.contains("volumes:") {
                assert!(yaml.contains(&format!("/srv/files/AppData/{}/data", app.id)));
            }
        }
    }
}

use crate::apps::OsSecretSource;
use lar_domain::apps::{AppSettings, EnvNeed, EnvOverride, GpuDevices};
use std::collections::BTreeSet;

fn installed(app: &StoreApp, arch: &str) -> Result<ComposeFile, DomainError> {
    let defaults = InstallDefaults {
        arch: arch.into(),
        puid: 1000,
        pgid: 1000,
        tz: "UTC".into(),
        files_root: "/srv/files".into(),
    };
    let file = ComposeFile::render(&app.compose, &defaults.store_render(&app.id, BTreeMap::new()))?;
    let mut settings = AppSettings::default();
    let env = &mut settings.overrides.env;
    for var in file
        .recipe_inputs()
        .into_iter()
        .filter(|v| v.need != EnvNeed::Set)
    {
        for service in var.services {
            env.push(EnvOverride {
                service,
                name: var.name.clone(),
                value: "sample-value".into(),
            });
        }
    }
    file.prepare_recipe(&OsSecretSource, env)?;
    settings.overrides.check(&file, &[])?;
    let ready = file.with_settings(&settings, &GpuDevices::default());
    ready.check_recipe()?;
    Ok(ready)
}

#[test]
fn directory_matches_local_installers_and_artwork() {
    let directory: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../web/src/apps/store/directory.json")).unwrap();
    let mut expected: BTreeSet<_> = directory["apps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["key"].as_str().unwrap())
        .collect();
    assert_eq!(expected.len(), 60);
    let media = |url: &str| url.starts_with("https://") || url.starts_with("/images/store/");
    for app in apps().unwrap().into_iter().skip(5) {
        assert!(expected.remove(app.main_service.as_str()), "{}", app.id);
        assert!(media(&app.icon) && !app.screenshots.is_empty(), "{}", app.id);
        assert!(app.screenshots.iter().all(|url| media(url)), "{}", app.id);
        assert_eq!(app.thumbnail, app.screenshots.first().cloned());
        for text in [&app.notes, &app.description, &app.tagline] {
            assert!(!text.en.is_empty() && text.pt_br.as_ref().is_some_and(|s| !s.is_empty()));
        }
    }
    assert!(expected.is_empty());
}

#[test]
fn bundled_apps_render_the_advertised_endpoints() {
    let mut ids = BTreeSet::new();
    let mut ports = BTreeSet::new();
    for app in apps().unwrap() {
        assert!(ids.insert(app.id.clone()));
        assert!(ports.insert(app.web_port.unwrap()));
        let rule = readiness(&app.main_service).unwrap();
        for path in rule.redirects.iter().chain([&app.web_path]) {
            assert!(path.starts_with('/') && !path.starts_with("//"));
        }
        for arch in ["amd64", "arm64"] {
            assert!(app.supports(arch));
            let file = installed(&app, arch).unwrap_or_else(|e| panic!("{}: {e}", app.id));
            assert!(file.clashing_port().is_none(), "{}", app.id);
            assert!(
                file.published_ports()
                    .iter()
                    .any(|port| port.service == app.main_service
                        && port.target == rule.target
                        && Some(port.published) == app.web_port),
                "{}",
                app.id
            );
            let yaml = file.to_yaml().unwrap().replace("$$", "");
            for marker in [
                "$AppID",
                "$TZ",
                "$PUID",
                "$PGID",
                "LAROS_RANDOM_",
                "/DATA/AppData/",
            ] {
                assert!(!yaml.contains(marker), "{}: {marker}", app.id);
            }
        }
    }
}

#[test]
#[ignore = "requires Docker Compose"]
fn bundled_compose_config() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    for app in apps().unwrap() {
        let file = installed(&app, "amd64").unwrap();
        let mut command = Command::new("docker")
            .args(["compose", "-p", "lar-store-check", "-f", "-", "config", "--quiet"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        command
            .stdin
            .take()
            .unwrap()
            .write_all(file.to_yaml().unwrap().as_bytes())
            .unwrap();
        assert!(command.wait().unwrap().success(), "{}", app.id);
    }
}
