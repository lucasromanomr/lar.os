use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{StreamExt, stream};
use lar_domain::DomainError;
use lar_domain::apps::{
    Container, ContainerAction, ContainerEngine, ContainerId, ContainerState, ContainerStats, LogStream,
    PortBinding,
};
use lar_domain::store::PortProtocol;
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::unix::pipe;
use tokio::process::Child;

use super::docker_cli;

/// Short Docker commands (list, start, stop) may take this long; `stop` alone waits up to 10 s.
const TIMEOUT: Duration = Duration::from_secs(60);
/// One JSON object per container, every field quoted by Docker itself.
const PS_FORMAT: &str = r#"{"id":{{json .ID}},"names":{{json .Names}},"image":{{json .Image}},"state":{{json .State}},"status":{{json .Status}},"project":{{json (.Label "com.docker.compose.project")}},"service":{{json (.Label "com.docker.compose.service")}},"ports":{{json .Ports}},"created":{{json .CreatedAt}}}"#;
const STATS_FORMAT: &str = r#"{"id":{{json .ID}},"cpu":{{json .CPUPerc}},"mem":{{json .MemUsage}}}"#;
/// Most host ports one published range may expand to.
const MAX_RANGE: u16 = 1000;

/// Docker through its command line (`docker ps`, `docker stats`, `docker logs`...).
/// Docker missing or stopped answers `Unavailable`, so Lar runs fine without it.
#[derive(Debug, Clone)]
pub struct DockerCliEngine {
    docker: PathBuf,
}

impl Default for DockerCliEngine {
    fn default() -> Self {
        Self {
            docker: PathBuf::from("docker"),
        }
    }
}

impl DockerCliEngine {
    /// Uses another `docker` binary (tests point this at a stand-in script).
    pub fn with_binary(docker: impl Into<PathBuf>) -> Self {
        Self {
            docker: docker.into(),
        }
    }

    async fn run(&self, args: &[&str]) -> Result<String, DomainError> {
        docker_cli::output(docker_cli::command(&self.docker).args(args), "docker", TIMEOUT).await
    }

    /// Starts `docker logs` with its stdout and stderr on one pipe, so lines keep their order.
    fn spawn_logs(
        &self,
        id: &ContainerId,
        tail: usize,
        follow: bool,
    ) -> Result<(Child, LineReader), DomainError> {
        let io = |e: std::io::Error| DomainError::external("docker logs", e);
        let (reader, writer) = std::io::pipe().map_err(io)?;
        let tail = tail.to_string();
        let mut args = vec!["logs", "--tail", &tail];
        if follow {
            args.push("--follow");
        }
        args.push(id.as_str());
        let child = {
            // The command keeps our copies of the write end; dropping it lets the reader see the end.
            let mut cmd = docker_cli::command(&self.docker);
            cmd.args(&args)
                .stdout(writer.try_clone().map_err(io)?)
                .stderr(writer);
            cmd.spawn()
                .map_err(|e| docker_cli::spawn_error("docker logs", e))?
        };
        let receiver = pipe::Receiver::from_owned_fd(OwnedFd::from(reader)).map_err(io)?;
        Ok((child, BufReader::new(receiver)))
    }
}

type LineReader = BufReader<pipe::Receiver>;

/// The next line, without its line break; invalid UTF-8 is replaced. `None` at the end.
async fn next_line(reader: &mut LineReader) -> Option<std::io::Result<String>> {
    let mut buf = Vec::new();
    match reader.read_until(b'\n', &mut buf).await {
        Ok(0) => None,
        Ok(_) => {
            let text = String::from_utf8_lossy(&buf);
            Some(Ok(text.trim_end_matches(['\n', '\r']).to_owned()))
        }
        Err(e) => Some(Err(e)),
    }
}

#[derive(Deserialize)]
struct PsRow {
    id: String,
    names: String,
    image: String,
    state: String,
    status: String,
    project: String,
    service: String,
    ports: String,
    created: String,
}

fn to_container(row: PsRow) -> Option<Container> {
    let some = |s: String| Some(s).filter(|s| !s.is_empty());
    Some(Container {
        id: ContainerId::parse(&row.id).ok()?,
        name: row.names.split(',').next().unwrap_or_default().to_owned(),
        image: row.image,
        state: match row.state.as_str() {
            "created" => ContainerState::Created,
            "running" => ContainerState::Running,
            "paused" => ContainerState::Paused,
            "restarting" => ContainerState::Restarting,
            "exited" => ContainerState::Exited,
            "dead" => ContainerState::Dead,
            _ => ContainerState::Other,
        },
        status: row.status,
        project: some(row.project),
        service: some(row.service),
        ports: parse_ports(&row.ports),
        created: parse_created(&row.created).unwrap_or(0),
    })
}

/// `0.0.0.0:8080->80/tcp, [::]:8080->80/tcp, 9000/tcp` → host bindings, once each.
fn parse_ports(text: &str) -> Vec<PortBinding> {
    let mut ports: Vec<PortBinding> = text
        .split(", ")
        .filter_map(|entry| {
            let (host, container) = entry.split_once("->")?;
            let (container, proto) = container.split_once('/').unwrap_or((container, "tcp"));
            let protocol = if proto == "udp" {
                PortProtocol::Udp
            } else {
                PortProtocol::Tcp
            };
            let (host_from, host_to) = range(host.rsplit(':').next()?)?;
            let (container_from, _) = range(container)?;
            let binding = move |offset: u16| PortBinding {
                host_port: host_from + offset,
                container_port: container_from.saturating_add(offset),
                protocol,
            };
            Some((0..=(host_to - host_from).min(MAX_RANGE)).map(binding))
        })
        .flatten()
        .collect();
    ports.sort_by_key(|p| (p.host_port, p.container_port, p.protocol));
    ports.dedup();
    ports
}

/// `8080` or `8000-8010`.
fn range(text: &str) -> Option<(u16, u16)> {
    let (from, to) = text.split_once('-').unwrap_or((text, text));
    let (from, to) = (from.trim().parse().ok()?, to.trim().parse().ok()?);
    (from <= to).then_some((from, to))
}

/// Docker's `2026-12-10 16:46:48 +0000 UTC` (or another offset) → Unix seconds.
fn parse_created(text: &str) -> Option<i64> {
    let mut parts = text.split_whitespace();
    let (date, time, offset) = (parts.next()?, parts.next()?, parts.next()?);
    let mut date = date.split('-').map(str::parse::<i64>);
    let (y, m, d) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
    let mut time = time.split(':').map(str::parse::<i64>);
    let (h, min, s) = (time.next()?.ok()?, time.next()?.ok()?, time.next()?.ok()?);
    let sign = match offset.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let offset: i64 = offset.get(1..)?.parse().ok()?;
    let offset_secs = sign * ((offset / 100) * 3600 + (offset % 100) * 60);
    Some(days_from_civil(y, m, d) * 86_400 + h * 3600 + min * 60 + s - offset_secs)
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[derive(Deserialize)]
struct StatsRow {
    id: String,
    cpu: String,
    mem: String,
}

/// `docker stats` counts CPU per core (200% = two cores busy); the domain wants
/// the share of the whole machine.
fn to_stats(row: &StatsRow, cores: f32) -> Option<ContainerStats> {
    let cpu: f32 = row.cpu.trim().trim_end_matches('%').parse().ok()?;
    let used = row.mem.split('/').next()?;
    Some(ContainerStats {
        cpu_percent: (cpu / cores.max(1.0)).clamp(0.0, 100.0),
        memory_bytes: parse_size(used)?,
    })
}

/// `904KiB`, `1.5GiB`, `12MB`, `0B` → bytes.
fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let at = text.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = text.split_at(at);
    let factor: f64 = match unit {
        "B" => 1.0,
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        "TiB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    let value: f64 = number.trim().parse().ok()?;
    Some((value * factor).round() as u64)
}

#[async_trait]
impl ContainerEngine for DockerCliEngine {
    async fn list(&self) -> Result<Vec<Container>, DomainError> {
        let out = self
            .run(&["ps", "--all", "--no-trunc", "--format", PS_FORMAT])
            .await?;
        Ok(out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|line| match serde_json::from_str::<PsRow>(line) {
                Ok(row) => to_container(row),
                Err(e) => {
                    tracing::warn!(error = %e, "unreadable docker ps line");
                    None
                }
            })
            .collect())
    }

    async fn stats(&self, ids: &[ContainerId]) -> Result<HashMap<ContainerId, ContainerStats>, DomainError> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let mut args = vec!["stats", "--no-stream", "--no-trunc", "--format", STATS_FORMAT];
        args.extend(ids.iter().map(ContainerId::as_str));
        let out = match self.run(&args).await {
            Ok(out) => out,
            // A container stopped meanwhile: usage is a nice-to-have, the list still shows.
            Err(DomainError::NotFound(_)) => return Ok(HashMap::new()),
            Err(e) => return Err(e),
        };
        let cores = std::thread::available_parallelism().map_or(1, usize::from) as f32;
        Ok(out
            .lines()
            .filter_map(|line| serde_json::from_str::<StatsRow>(line).ok())
            .filter_map(|row| Some((ContainerId::parse(&row.id).ok()?, to_stats(&row, cores)?)))
            .collect())
    }

    async fn act(&self, id: &ContainerId, action: ContainerAction) -> Result<(), DomainError> {
        let verb = match action {
            ContainerAction::Start => "start",
            ContainerAction::Stop => "stop",
            ContainerAction::Restart => "restart",
        };
        self.run(&[verb, id.as_str()]).await.map(drop)
    }

    async fn logs(&self, id: &ContainerId, tail: usize) -> Result<Vec<String>, DomainError> {
        let (mut child, mut reader) = self.spawn_logs(id, tail, false)?;
        let read_all = async {
            let mut lines = Vec::new();
            while let Some(line) = next_line(&mut reader).await {
                lines.push(line.map_err(|e| DomainError::external("docker logs", e))?);
            }
            let status = child
                .wait()
                .await
                .map_err(|e| DomainError::external("docker logs", e))?;
            Ok::<_, DomainError>((lines, status))
        };
        let (lines, status) = tokio::time::timeout(TIMEOUT, read_all)
            .await
            .map_err(|_| DomainError::external("docker logs", "took too long and was stopped"))??;
        if status.success() {
            Ok(lines)
        } else {
            Err(docker_cli::failure("docker logs", &lines.join("\n")))
        }
    }

    async fn follow_logs(&self, id: &ContainerId, tail: usize) -> Result<LogStream, DomainError> {
        // Fail now, not inside the stream, when the container does not exist.
        self.run(&[
            "inspect",
            "--type",
            "container",
            "--format",
            "{{.Id}}",
            id.as_str(),
        ])
        .await?;
        let (child, reader) = self.spawn_logs(id, tail, true)?;
        // The child rides along in the stream state: dropping the stream kills `docker logs`.
        let lines = stream::unfold((child, reader), |(child, mut reader)| async move {
            let line = next_line(&mut reader).await?;
            let item = line.map_err(|e| DomainError::external("docker logs", e));
            Some((item, (child, reader)))
        });
        Ok(lines.boxed())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn reads_docker_ps_lines() {
        let line = r#"{"id":"1e614ebc0c5e","names":"web,alias","image":"busybox","state":"running","status":"Up 2 seconds","project":"lar-x","service":"","ports":"0.0.0.0:18080->80/tcp, [::]:18080->80/tcp, 0.0.0.0:18081->81/udp, 9000/tcp","created":"2026-12-10 16:46:48 +0000 UTC"}"#;
        let c = to_container(serde_json::from_str(line).unwrap()).unwrap();
        assert_eq!((c.id.as_str(), c.name.as_str()), ("1e614ebc0c5e", "web"));
        assert_eq!(c.state, ContainerState::Running);
        assert_eq!(
            (c.project.as_deref(), c.service.as_deref()),
            (Some("lar-x"), None)
        );
        let ports: Vec<_> = c
            .ports
            .iter()
            .map(|p| (p.host_port, p.container_port, p.protocol))
            .collect();
        assert_eq!(
            ports,
            [(18080, 80, PortProtocol::Tcp), (18081, 81, PortProtocol::Udp)]
        );
        assert_eq!(c.created, 1_796_921_208);
    }

    #[test]
    fn expands_port_ranges_with_a_limit() {
        let ports = parse_ports("0.0.0.0:8000-8002->9000-9002/tcp");
        let pairs: Vec<_> = ports.iter().map(|p| (p.host_port, p.container_port)).collect();
        assert_eq!(pairs, [(8000, 9000), (8001, 9001), (8002, 9002)]);
        assert_eq!(
            parse_ports("0.0.0.0:1-65535->1-65535/tcp").len(),
            usize::from(MAX_RANGE) + 1
        );
        assert!(parse_ports("").is_empty());
    }

    #[test]
    fn created_dates_honour_offsets() {
        assert_eq!(parse_created("1970-01-01 00:00:00 +0000 UTC"), Some(0));
        assert_eq!(parse_created("1970-01-01 00:00:00 -0300 -03"), Some(3 * 3600));
        assert_eq!(parse_created("2000-03-01 00:00:00 +0000 UTC"), Some(951_868_800));
        assert_eq!(parse_created("garbage"), None);
    }

    #[test]
    fn stats_are_machine_shares_and_bytes() {
        let row = StatsRow {
            id: "x".into(),
            cpu: "50.00%".into(),
            mem: "1.5MiB / 15.71GiB".into(),
        };
        let stats = to_stats(&row, 4.0).unwrap();
        assert_eq!(stats.cpu_percent, 12.5);
        assert_eq!(stats.memory_bytes, 1_572_864);
        assert_eq!(parse_size("904KiB"), Some(925_696));
        assert_eq!(parse_size("0B"), Some(0));
        assert_eq!(parse_size("12XB"), None);
    }

    /// A `docker` stand-in: `logs` prints two lines on stdout and one on stderr,
    /// `start ghost` fails like Docker does for an unknown container.
    fn fake_docker(dir: &std::path::Path) -> PathBuf {
        let script = dir.join("docker");
        std::fs::write(
            &script,
            "#!/bin/sh\ncase \"$1 $2\" in\n  'start ghost') echo 'Error response from daemon: No such container: ghost' >&2; exit 1;;\n  logs*) echo one; echo two >&2; printf 'three';;\n  *) exit 0;;\nesac\n",
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    #[tokio::test]
    async fn logs_merge_both_outputs_and_errors_map() {
        let dir = tempfile::tempdir().unwrap();
        let engine = DockerCliEngine::with_binary(fake_docker(dir.path()));
        let id = ContainerId::parse("web").unwrap();
        assert_eq!(engine.logs(&id, 10).await.unwrap(), ["one", "two", "three"]);
        let followed: Vec<_> = engine
            .follow_logs(&id, 10)
            .await
            .unwrap()
            .map(Result::unwrap)
            .collect()
            .await;
        assert_eq!(followed, ["one", "two", "three"]);
        let ghost = ContainerId::parse("ghost").unwrap();
        let err = engine.act(&ghost, ContainerAction::Start).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
        assert!(engine.stats(&[]).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn missing_docker_is_unavailable() {
        let engine = DockerCliEngine::with_binary("/nonexistent/docker");
        assert!(matches!(
            engine.list().await,
            Err(DomainError::Unavailable("Docker"))
        ));
        let id = ContainerId::parse("web").unwrap();
        assert!(matches!(
            engine.logs(&id, 1).await,
            Err(DomainError::Unavailable("Docker"))
        ));
    }

    /// Needs a running Docker daemon and network to pull `busybox`.
    #[tokio::test]
    #[ignore = "needs a Docker daemon"]
    async fn talks_to_a_real_docker() {
        let engine = DockerCliEngine::default();
        let name = "lar-engine-test";
        let status = tokio::process::Command::new("docker")
            .args(["run", "-d", "--rm", "--name", name, "-p", "18999:80", "busybox"])
            .args(["sh", "-c", "echo hello; echo oops >&2; sleep 30"])
            .status()
            .await
            .unwrap();
        assert!(status.success());
        tokio::time::sleep(Duration::from_secs(1)).await;
        let list = engine.list().await.unwrap();
        let c = list.iter().find(|c| c.name == name).unwrap();
        assert_eq!(c.state, ContainerState::Running);
        assert_eq!(c.ports[0].host_port, 18999);
        assert!(c.created > 1_700_000_000);
        let id = c.id.clone();
        assert_eq!(engine.logs(&id, 10).await.unwrap(), ["hello", "oops"]);
        let first = engine
            .follow_logs(&id, 10)
            .await
            .unwrap()
            .next()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first, "hello");
        let stats = engine.stats(std::slice::from_ref(&id)).await.unwrap();
        assert!(stats[&id].memory_bytes > 0);
        engine.act(&id, ContainerAction::Stop).await.unwrap();
        let missing = ContainerId::parse("lar-no-such-container").unwrap();
        assert!(matches!(
            engine.logs(&missing, 1).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            engine.follow_logs(&missing, 1).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
