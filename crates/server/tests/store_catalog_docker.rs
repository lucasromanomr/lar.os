//! Smoke test of real store apps on the real Docker daemon: the Compose
//! catalog zip goes through the real download, converter, plan and install,
//! then every app must be running without restarts and answer HTTP on its
//! web port. Images Docker Hub refuses with 429 are skipped, not failed.
//!
//! Needs Docker, root and the catalog zip:
//! `LAR_SMOKE_CATALOG_ZIP=/path/main.zip cargo test -p lar-server --test store_catalog_docker -- --ignored --nocapture`
//! (`LAR_SMOKE_APPS=openlist,syncthing` picks other apps).
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with apps_docker.rs, which uses every field
mod support {
    pub mod real_docker;
}

use std::time::Duration;

use lar_application::apps::{InstallStoreApp, PlanInstall, RemoveApp};
use lar_domain::apps::{AppId, EnvNeed, EnvOverride, JobPhase};
use lar_domain::store::{Catalog, CatalogSource, SourceId, SourceKind, SourceUrl, StoreSource};
use lar_infrastructure::store::ArchiveCatalogSource;
use support::real_docker::RealDocker;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

const APPS: &str = "openlist,uptimekuma,syncthing,vaultwarden,adguardhome,freshrss,libredbstudio,navidrome";

/// Serves `zip` once per connection on a local port and reads it through the real catalog source.
async fn catalog(zip: Vec<u8>) -> Catalog {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/main.zip", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut request = [0u8; 4096];
            let _ = socket.read(&mut request).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                zip.len()
            );
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(&zip).await;
        }
    });
    let work = tempfile::tempdir().unwrap();
    let adapter = ArchiveCatalogSource::new(work.path(), ArchiveCatalogSource::MAX_BYTES).unwrap();
    let source = StoreSource {
        id: SourceId::parse("casaos").unwrap(),
        name: "CasaOS".into(),
        url: SourceUrl::parse(&url).unwrap(),
        kind: SourceKind::Casaos,
        enabled: true,
        builtin: true,
    };
    adapter.fetch(&source, None).await.unwrap().unwrap().catalog
}

/// The first line an HTTP server answers on `port`, if any.
async fn http_status(port: u16, path: &str) -> Option<String> {
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.ok()?;
    let request = format!("GET {path} HTTP/1.0\r\nHost: localhost\r\n\r\n");
    stream.write_all(request.as_bytes()).await.ok()?;
    let mut buf = vec![0u8; 256];
    let n = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut buf))
        .await
        .ok()?
        .ok()?;
    let text = String::from_utf8_lossy(&buf[..n]);
    text.starts_with("HTTP/")
        .then(|| text.lines().next().unwrap_or_default().to_owned())
}

/// `(container, status, restarts)` of every container of app `id`.
async fn containers(id: &str) -> Vec<(String, String, String)> {
    let label = format!("label=com.docker.compose.project=lar-{id}");
    let out = Command::new("docker")
        .args(["ps", "-a", "--filter", &label, "--format", "{{.Names}}"])
        .output()
        .await
        .unwrap();
    let mut found = Vec::new();
    for name in String::from_utf8_lossy(&out.stdout).lines() {
        let inspect = Command::new("docker")
            .args(["inspect", "-f", "{{.State.Status}} {{.RestartCount}}", name])
            .output()
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&inspect.stdout).trim().to_owned();
        let (status, restarts) = text.split_once(' ').unwrap_or((&text, "?"));
        found.push((name.to_owned(), status.to_owned(), restarts.to_owned()));
    }
    found
}

/// The `TZ` and the length of `JWT_SECRET` the container `name` runs with.
async fn env_facts(name: &str) -> String {
    let out = Command::new("docker")
        .args(["inspect", "-f", "{{range .Config.Env}}{{println .}}{{end}}", name])
        .output()
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let tz = text
        .lines()
        .find_map(|l| l.strip_prefix("TZ="))
        .unwrap_or("-")
        .to_owned();
    match text.lines().find_map(|l| l.strip_prefix("JWT_SECRET=")) {
        Some(secret) => format!("TZ={tz} JWT_SECRET={} chars", secret.len()),
        None => format!("TZ={tz}"),
    }
}

/// Installs `id` with the plan's port suggestions, its permissions allowed
/// and a value for missing passwords.
async fn install(docker: &RealDocker, id: &AppId) -> Result<(), String> {
    let plan = PlanInstall::new(docker.rt.clone())
        .execute(id, &Default::default())
        .await
        .map_err(|e| e.to_string())?;
    let ports = plan
        .conflicts
        .iter()
        .filter_map(|c| Some((c.port, c.suggestion?)))
        .collect();
    let env = plan
        .env
        .iter()
        .filter(|v| v.need == EnvNeed::Missing && v.name.contains("PASSWORD"))
        .flat_map(|v| {
            v.services.iter().map(|s| EnvOverride {
                service: s.clone(),
                name: v.name.clone(),
                value: "smoke-Test-pass-1".into(),
            })
        })
        .collect();
    // The test stands for the user who read the permissions and allowed them.
    let approved = plan.permissions.is_elevated().then_some(&plan.permissions);
    let ticket = InstallStoreApp::new(docker.rt.clone())
        .execute(id, &ports, env, approved)
        .await
        .map_err(|e| e.to_string())?;
    let job = docker.finished(ticket.job_id).await;
    match job.phase {
        JobPhase::Done => Ok(()),
        _ => Err(job.error.unwrap_or_default()),
    }
}

#[tokio::test]
#[ignore = "needs Docker, root and LAR_SMOKE_CATALOG_ZIP"]
async fn popular_store_apps_install_and_answer() {
    let zip = std::fs::read(std::env::var("LAR_SMOKE_CATALOG_ZIP").unwrap()).unwrap();
    let docker = RealDocker::new(catalog(zip).await).await;
    let ids: Vec<AppId> = std::env::var("LAR_SMOKE_APPS")
        .unwrap_or_else(|_| APPS.into())
        .split(',')
        .map(|a| AppId::parse(a.trim()).unwrap())
        .collect();
    let mut installed = Vec::new();
    let mut report = Vec::new();
    for id in &ids {
        match install(&docker, id).await {
            Ok(()) => installed.push(id.clone()),
            Err(e) if e.contains("429") || e.contains("toomanyrequests") => {
                report.push(format!("{id}: SKIPPED (Docker Hub 429)"))
            }
            Err(e) => report.push(format!("{id}: INSTALL FAILED: {e}")),
        }
    }
    tokio::time::sleep(Duration::from_secs(45)).await;
    for id in &installed {
        let record = docker.rt.repo.get(id).await.unwrap().unwrap();
        let mut answer = None;
        for _ in 0..12 {
            answer = match record.web_port {
                Some(port) => http_status(port, &record.web_path).await,
                None => Some("no web port".into()),
            };
            if answer.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
        let list = containers(id.as_str()).await;
        let healthy = !list.is_empty()
            && list
                .iter()
                .all(|(_, status, restarts)| status == "running" && restarts == "0");
        let verdict = if healthy && answer.is_some() {
            "OK"
        } else {
            "FAILED"
        };
        let env = match list.first() {
            Some((name, _, _)) => env_facts(name).await,
            None => String::new(),
        };
        report.push(format!(
            "{id}: {verdict} port {:?} http {answer:?} containers {list:?} {env}",
            record.web_port
        ));
    }
    for id in &installed {
        let ticket = RemoveApp::new(docker.rt.clone()).execute(id, true).await.unwrap();
        docker.finished(ticket.job_id).await;
    }
    println!("{}", report.join("\n"));
    docker.shutdown.cancel();
    assert!(!report.iter().any(|r| r.contains("FAILED")), "{report:#?}");
}
