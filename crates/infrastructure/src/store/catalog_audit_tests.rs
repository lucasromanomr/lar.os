//! Audit of a whole extracted Compose catalog through the real converter and
//! renderer. Not part of the normal run: point `LAR_AUDIT_CATALOG` at an
//! `Apps/` folder and run
//! `cargo test -p lar-infrastructure catalog_audit -- --ignored --nocapture`.

use std::collections::BTreeMap;

use lar_domain::apps::{ComposeFile, EnvNeed, InstallDefaults};

use super::casaos_app::convert;

const FILES_ROOT: &str = "/srv/files";

/// Extensions of bind sources that are files, not folders.
const FILE_EXTENSIONS: [&str; 14] = [
    "conf", "yml", "yaml", "json", "toml", "ini", "env", "txt", "db", "sqlite", "sock", "xml", "js", "cfg",
];

fn looks_like_file(path: &str) -> bool {
    let last = path.rsplit('/').next().unwrap_or_default();
    path.ends_with("/localtime")
        || last
            .rsplit_once('.')
            .is_some_and(|(stem, ext)| !stem.is_empty() && FILE_EXTENSIONS.contains(&ext))
}

/// `$NAME` or `${NAME}` without a default left in `yaml` (`$$` is a plain `$`).
fn undefined_vars(yaml: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = yaml;
    while let Some(at) = rest.find('$') {
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('$') {
            rest = tail;
            continue;
        }
        let (name, has_default) = match after.strip_prefix('{') {
            Some(braced) => {
                let body = braced.split('}').next().unwrap_or_default();
                let name: String = body
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                (name, body.contains('-') || body.contains('+'))
            }
            None => (
                after
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect(),
                false,
            ),
        };
        if !name.is_empty()
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && !has_default
            && !found.contains(&name)
        {
            found.push(name);
        }
        rest = after;
    }
    found
}

#[derive(Default)]
struct Report {
    apps: usize,
    converted: usize,
    rendered: usize,
    with_notes: usize,
    no_web_port: Vec<String>,
    web_port_unpublished: Vec<String>,
    undefined: BTreeMap<String, Vec<String>>,
    missing_env: BTreeMap<String, Vec<String>>,
    generated_env: BTreeMap<String, Vec<String>>,
    file_binds: Vec<String>,
    file_binds_made_folders: Vec<String>,
    failures: Vec<String>,
}

fn audit_one(report: &mut Report, dir: &str, compose: &str, defaults: &InstallDefaults) {
    report.apps += 1;
    let app = match convert(dir, compose, "casaos") {
        Ok(app) => app,
        Err(e) => return report.failures.push(format!("{dir}: convert: {e}")),
    };
    report.converted += 1;
    report.with_notes += usize::from(!app.notes.en.is_empty());
    let file = match ComposeFile::render(&app.compose, &defaults.store_render(&app.id, BTreeMap::new())) {
        Ok(file) => file,
        Err(e) => return report.failures.push(format!("{dir}: render: {e}")),
    };
    report.rendered += 1;
    let host_network = file.services().any(|(name, s)| {
        name == app.main_service && s.get("network_mode").and_then(|v| v.as_str()) == Some("host")
    });
    match app.web_port {
        None => report.no_web_port.push(dir.to_owned()),
        Some(p) if !host_network && !file.published_ports().iter().any(|sp| sp.published == p) => {
            report.web_port_unpublished.push(format!("{dir}:{p}"));
        }
        Some(_) => {}
    }
    let undefined = undefined_vars(&file.to_yaml().unwrap_or_default());
    if !undefined.is_empty() {
        report.undefined.insert(dir.to_owned(), undefined);
    }
    for var in file.env_vars() {
        let list = match var.need {
            EnvNeed::Missing => &mut report.missing_env,
            EnvNeed::Generated => &mut report.generated_env,
            EnvNeed::Set => continue,
        };
        list.entry(dir.to_owned()).or_default().push(var.name);
    }
    let data_dir = format!("{FILES_ROOT}/AppData/{}", app.id);
    let made = file.data_mounts(&data_dir);
    for src in file.bind_sources().into_iter().filter(|s| looks_like_file(s)) {
        if made.iter().any(|m| format!("{data_dir}/{}", m.folder) == src) {
            report.file_binds_made_folders.push(format!("{dir}: {src}"));
        }
        report.file_binds.push(format!("{dir}: {src}"));
    }
}

#[test]
#[ignore = "needs an extracted catalog in LAR_AUDIT_CATALOG"]
fn catalog_audit() {
    let root = std::env::var("LAR_AUDIT_CATALOG").expect("LAR_AUDIT_CATALOG=<path to Apps/>");
    let defaults = InstallDefaults {
        arch: "arm64".into(),
        puid: 1000,
        pgid: 1000,
        tz: "America/Sao_Paulo".into(),
        files_root: FILES_ROOT.into(),
    };
    let mut dirs: Vec<_> = std::fs::read_dir(&root).unwrap().filter_map(Result::ok).collect();
    dirs.sort_by_key(|d| d.file_name());
    let mut report = Report::default();
    for entry in dirs {
        let Ok(compose) = std::fs::read_to_string(entry.path().join("docker-compose.yml")) else {
            continue;
        };
        audit_one(
            &mut report,
            &entry.file_name().to_string_lossy(),
            &compose,
            &defaults,
        );
    }
    let r = &report;
    println!(
        "apps {} converted {} rendered {} with notes {}",
        r.apps, r.converted, r.rendered, r.with_notes
    );
    println!("failures {:#?}", r.failures);
    println!("no web port ({}) {:?}", r.no_web_port.len(), r.no_web_port);
    println!(
        "web port not published ({}) {:?}",
        r.web_port_unpublished.len(),
        r.web_port_unpublished
    );
    println!("undefined variables ({}) {:#?}", r.undefined.len(), r.undefined);
    println!("missing env ({}) {:#?}", r.missing_env.len(), r.missing_env);
    println!("generated env ({}) {:#?}", r.generated_env.len(), r.generated_env);
    println!("file binds ({}) {:#?}", r.file_binds.len(), r.file_binds);
    println!(
        "file binds made folders ({}) {:#?}",
        r.file_binds_made_folders.len(),
        r.file_binds_made_folders
    );
    assert!(r.failures.is_empty(), "{:#?}", r.failures);
    assert!(
        r.file_binds_made_folders.is_empty(),
        "{:#?}",
        r.file_binds_made_folders
    );
}

#[test]
fn spots_files_and_undefined_variables() {
    assert!(looks_like_file("/etc/resolv.conf"));
    assert!(looks_like_file("/etc/localtime"));
    assert!(!looks_like_file("/srv/AppData/x/config"));
    assert!(!looks_like_file("/srv/AppData/x/.config"));
    assert_eq!(
        undefined_vars("a: $X\nb: ${Y:-1}\nc: $$Z\nd: ${W}\ne: $1"),
        ["X", "W"]
    );
}
