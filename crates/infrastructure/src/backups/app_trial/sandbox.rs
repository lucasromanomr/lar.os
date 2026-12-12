//! Fixed, local-only Docker commands. The runner has no access to user
//! Compose files, mounts, the Docker socket, credentials or external networks.

use std::process::Stdio;
use std::time::Duration;

use lar_domain::backups::TrialFailure;
use serde_json::Value;
use tokio::process::{Child, Command};

use TrialFailure::{Capacity, Image, Isolation, Startup};

// Selection Memos 26.11.3. Never substitute an installed tag or pull on demand.
const IMAGE: &str = "neosmemo/memos@sha256:544d36b5f2a0747addb16e320bd601fddf626e29d71ddcbd371c3443c2636274";

const RUN: &[&str] = &[
    "run",
    "--rm",
    "--detach",
    "--pull=never",
    "--network=none",
    "--ipc=none",
    "--read-only",
    "--user=65534:65534",
    "--cap-drop=ALL",
    "--security-opt=no-new-privileges",
    "--pids-limit=80",
    "--memory=256m",
    "--memory-swap=256m",
    "--cpus=0.5",
    "--log-driver=none",
    "--tmpfs=/var/opt/memos:rw,nosuid,noexec,nodev,mode=1777,size=96m",
    "--tmpfs=/tmp:rw,nosuid,noexec,nodev,mode=1777,size=8m",
    "--entrypoint=/bin/busybox",
    IMAGE,
    "sleep",
    "120",
];

fn docker(args: &[&str]) -> Command {
    let mut command = Command::new("docker");
    command
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("HOME", "/nonexistent")
        .arg("--host=unix:///var/run/docker.sock")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

async fn output(args: &[&str]) -> Result<String, TrialFailure> {
    let result = docker(args)
        .stdout(Stdio::piped())
        .output()
        .await
        .map_err(|_| Isolation)?;
    if !result.status.success() {
        return Err(Isolation);
    }
    String::from_utf8(result.stdout).map_err(|_| Isolation)
}

async fn success(args: &[&str]) -> bool {
    docker(args).status().await.is_ok_and(|s| s.success())
}

fn capacity(meminfo: &str) -> bool {
    meminfo
        .lines()
        .find_map(|line| {
            line.strip_prefix("MemAvailable:")?
                .split_whitespace()
                .next()?
                .parse::<u64>()
                .ok()
        })
        .is_some_and(|kib| kib >= 384 * 1024)
}

fn supported(info: &Value) -> bool {
    // Rootless daemons may accept these flags and silently ignore them.
    info["OSType"] == "linux"
        && [
            "MemoryLimit",
            "SwapLimit",
            "CpuCfsPeriod",
            "CpuCfsQuota",
            "PidsLimit",
        ]
        .iter()
        .all(|field| info[*field] == true)
        && info["SecurityOptions"].as_array().is_some_and(|options| {
            options
                .iter()
                .any(|s| s.as_str().is_some_and(|name| name.starts_with("name=seccomp")))
        })
}

pub(super) async fn preflight() -> Result<(), TrialFailure> {
    let info = output(&["info", "--format", "{{json .}}"]).await?;
    if !supported(&serde_json::from_str(&info).map_err(|_| Isolation)?) {
        return Err(Isolation);
    }
    let meminfo = tokio::fs::read_to_string("/proc/meminfo")
        .await
        .map_err(|_| Capacity)?;
    if !capacity(&meminfo) {
        return Err(Capacity);
    }
    if !success(&["image", "inspect", IMAGE]).await {
        return Err(Image);
    }
    Ok(())
}

pub(super) async fn launch() -> Result<String, TrialFailure> {
    let output = output(RUN).await?;
    let id = output.trim();
    if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Isolation);
    }
    Ok(id.to_owned())
}

pub(super) fn writer(id: &str, target: &'static str) -> Result<Child, TrialFailure> {
    docker(&["exec", "-i", id, "/bin/busybox", "dd", target, "bs=65536"])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| Isolation)
}

pub(super) async fn probe(id: &str) -> Result<(), TrialFailure> {
    if !success(&["exec", "-d", id, "/usr/local/memos/memos"]).await {
        return Err(Startup);
    }
    for _ in 0..24 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if success(&[
            "exec",
            id,
            "/bin/busybox",
            "wget",
            "-q",
            "-Y",
            "off",
            "-O",
            "/dev/null",
            "http://127.0.0.1:5230/healthz",
        ])
        .await
        {
            return Ok(());
        }
    }
    Err(Startup)
}

pub(super) async fn remove(id: &str) -> Result<(), TrialFailure> {
    if success(&["rm", "--force", id]).await {
        Ok(())
    } else {
        Err(Isolation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_resources_and_enforced_limits() {
        assert!(capacity("MemAvailable:   393216 kB"));
        assert!(!capacity("MemAvailable:   393215 kB"));
        assert!(!capacity("MemTotal:   999999 kB"));
        let info = serde_json::json!({
            "OSType":"linux", "MemoryLimit":true, "SwapLimit":true, "PidsLimit":true,
            "CpuCfsPeriod":true, "CpuCfsQuota":true, "SecurityOptions":["name=seccomp,profile=builtin"]
        });
        assert!(supported(&info));
        for key in [
            "MemoryLimit",
            "SwapLimit",
            "CpuCfsPeriod",
            "CpuCfsQuota",
            "PidsLimit",
            "SecurityOptions",
        ] {
            let mut daemon = info.clone();
            daemon[key] = Value::Bool(false);
            assert!(!supported(&daemon));
        }
    }

    #[test]
    fn runs_only_a_fixed_image_with_an_exit_timer_and_no_host_access() {
        assert!(IMAGE.starts_with("neosmemo/memos@sha256:"));
        assert!(RUN.ends_with(&[IMAGE, "sleep", "120"]));
        for arg in [
            "--rm",
            "--network=none",
            "--read-only",
            "--cap-drop=ALL",
            "--pull=never",
            "--user=65534:65534",
        ] {
            assert!(RUN.contains(&arg));
        }
        for arg in RUN {
            assert!(!arg.starts_with("--volume"));
            assert!(!arg.starts_with("--mount"));
            assert!(!arg.starts_with("--publish"));
            assert!(!arg.starts_with("--privileged"));
        }
    }
}
