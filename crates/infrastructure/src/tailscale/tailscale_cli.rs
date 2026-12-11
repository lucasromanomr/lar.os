//! [`TailscaleClient`] over the `tailscale` command line and `systemctl`.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::{Issued, KeyMaterial};
use lar_domain::tailscale::{ServedPort, TailscaleClient, TailscaleState, TailscaleStatus, UpOptions};
use tokio::process::Command;

use super::command::{output, run};
use super::lan_routes::{lan_routes, system_interfaces};
use super::prefs_json::parse_prefs;
use super::status_json::parse;

const INSTALLER: &str = "https://tailscale.com/install.sh";
/// The installer script is a few dozen KB; anything far bigger is not it.
const INSTALLER_MAX_BYTES: usize = 1024 * 1024;
const QUICK: Duration = Duration::from_secs(15);
const UP_WITH_KEY: Duration = Duration::from_secs(60);
const CERT: Duration = Duration::from_secs(120);
const INSTALL: Duration = Duration::from_secs(600);
/// How long a browser sign-in may stay open before the waiting client is stopped.
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);

/// Drives the official client. Files it needs (auth key handoff, certificate
/// output, installer) live briefly in `work_dir` (`0700`).
#[derive(Debug, Clone)]
pub struct TailscaleCli {
    program: PathBuf,
    systemctl: PathBuf,
    tun: PathBuf,
    installer_url: String,
    work_dir: PathBuf,
}

impl TailscaleCli {
    /// The real machine: `tailscale` and `systemctl` from the PATH, `/dev/net/tun`.
    pub fn new(work_dir: PathBuf) -> Result<Self, DomainError> {
        Self::with_paths(
            "tailscale".into(),
            "systemctl".into(),
            "/dev/net/tun".into(),
            INSTALLER.into(),
            work_dir,
        )
    }

    /// Same, with every outside path given (tests point them at fakes).
    pub fn with_paths(
        program: PathBuf,
        systemctl: PathBuf,
        tun: PathBuf,
        installer_url: String,
        work_dir: PathBuf,
    ) -> Result<Self, DomainError> {
        private_dir(&work_dir)?;
        super::super::certificates::install_crypto_provider();
        Ok(Self {
            program,
            systemctl,
            tun,
            installer_url,
            work_dir,
        })
    }

    fn temp_file(&self, prefix: &str) -> Result<tempfile::NamedTempFile, DomainError> {
        // NamedTempFile is created with mode 0600 and removed when dropped.
        tempfile::Builder::new()
            .prefix(prefix)
            .tempfile_in(&self.work_dir)
            .map_err(|e| DomainError::external("tailscale work file", e))
    }

    async fn download_installer(&self) -> Result<Vec<u8>, DomainError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| DomainError::external("tailscale installer", e))?;
        let res = client
            .get(&self.installer_url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| DomainError::external("tailscale installer", e))?;
        let body = res
            .bytes()
            .await
            .map_err(|e| DomainError::external("tailscale installer", e))?;
        if body.len() > INSTALLER_MAX_BYTES || !body.starts_with(b"#!") {
            return Err(DomainError::external(
                "tailscale installer",
                "unexpected download",
            ));
        }
        Ok(body.to_vec())
    }
}

/// Creates `dir` if needed and limits it to its owner.
fn private_dir(dir: &Path) -> Result<(), DomainError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).map_err(|e| DomainError::external("tailscale work dir", e))?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| DomainError::external("tailscale work dir", e))
}

/// Arguments of `tailscale up` for `options`. `--reset` makes every run state
/// the whole configuration, so an option left out is really off.
fn up_args(options: &UpOptions, lan: &[String]) -> Vec<String> {
    let mut args = vec!["up".to_owned(), "--reset".to_owned()];
    // A server keeps its own DNS setup (it may be the home's DNS server itself).
    args.push("--accept-dns=false".to_owned());
    if let Some(name) = &options.hostname {
        args.push(format!("--hostname={name}"));
    }
    if options.ssh {
        args.push("--ssh".to_owned());
    }
    if options.exit_node {
        args.push("--advertise-exit-node".to_owned());
    }
    if options.advertise_lan && !lan.is_empty() {
        args.push(format!("--advertise-routes={}", lan.join(",")));
    }
    args
}

/// A `ts.net` machine name: dot-separated labels of letters, digits and hyphens.
fn is_ts_net_name(name: &str) -> bool {
    name.ends_with(".ts.net")
        && name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

#[async_trait]
impl TailscaleClient for TailscaleCli {
    async fn status(&self) -> Result<TailscaleStatus, DomainError> {
        let out = match output("tailscale", &self.program, ["status", "--json"], QUICK).await {
            Err(DomainError::Unavailable(_)) => {
                return Ok(TailscaleStatus::only(TailscaleState::NotInstalled));
            }
            other => other?,
        };
        if !tokio::fs::try_exists(&self.tun).await.unwrap_or(false) {
            return Ok(TailscaleStatus::only(TailscaleState::MissingTun));
        }
        match parse(&out.stdout) {
            Ok(status) => Ok(status),
            // With no daemon the client exits non-zero and prints no JSON.
            Err(_) if !out.status.success() => Ok(TailscaleStatus::only(TailscaleState::ServiceDown)),
            Err(e) => Err(e),
        }
    }

    async fn install(&self) -> Result<(), DomainError> {
        let script = self.download_installer().await?;
        let file = self.temp_file("install-")?;
        tokio::fs::write(file.path(), script)
            .await
            .map_err(|e| DomainError::external("tailscale installer", e))?;
        let log = run("tailscale installer", "sh", [file.path()], INSTALL).await?;
        tracing::info!(output = %log.trim(), "tailscale installer finished");
        self.start_service().await
    }

    async fn start_service(&self) -> Result<(), DomainError> {
        run(
            "systemctl",
            &self.systemctl,
            ["enable", "--now", "tailscaled"],
            QUICK,
        )
        .await
        .map(drop)
    }

    async fn up(&self, options: &UpOptions) -> Result<(), DomainError> {
        let lan = if options.advertise_lan {
            lan_routes(&system_interfaces())
        } else {
            Vec::new()
        };
        let mut args = up_args(options, &lan);
        if let Some(key) = &options.auth_key {
            // Through a file, so the key never shows in the process list.
            let file = self.temp_file("key-")?;
            tokio::fs::write(file.path(), key.expose())
                .await
                .map_err(|e| DomainError::external("tailscale key file", e))?;
            args.push(format!("--auth-key=file:{}", file.path().display()));
            return run("tailscale", &self.program, &args, UP_WITH_KEY)
                .await
                .map(drop);
        }
        // Without a key `up` waits for the browser sign-in; keep it running in
        // the background (bounded) and come back once the link is out.
        let mut child = Command::new(&self.program)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| DomainError::external("tailscale", e))?;
        tokio::spawn(async move {
            let _ = tokio::time::timeout(LOGIN_WINDOW, child.wait()).await;
        });
        for _ in 0..40 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let s = self.status().await?;
            if s.auth_url.is_some() || s.state == TailscaleState::Running {
                break;
            }
        }
        Ok(())
    }

    async fn current_options(&self) -> Result<Option<UpOptions>, DomainError> {
        let out = output("tailscale", &self.program, ["debug", "prefs"], QUICK).await?;
        if !out.status.success() {
            return Ok(None);
        }
        parse_prefs(&out.stdout).map(Some)
    }

    async fn down(&self) -> Result<(), DomainError> {
        run("tailscale", &self.program, ["down"], QUICK).await.map(drop)
    }

    async fn logout(&self) -> Result<(), DomainError> {
        run("tailscale", &self.program, ["logout"], QUICK).await.map(drop)
    }

    async fn certificate(&self, dns_name: &str) -> Result<Issued, DomainError> {
        if !is_ts_net_name(dns_name) {
            return Err(DomainError::Invalid("not a ts.net machine name".into()));
        }
        let cert = self.temp_file("cert-")?;
        let key = self.temp_file("key-")?;
        let args = [
            "cert".as_ref(),
            "--cert-file".as_ref(),
            cert.path().as_os_str(),
            "--key-file".as_ref(),
            key.path().as_os_str(),
            dns_name.as_ref(),
        ];
        run("tailscale cert", &self.program, args, CERT).await?;
        let read = |p: PathBuf| async move {
            tokio::fs::read_to_string(p)
                .await
                .map_err(|e| DomainError::external("tailscale cert", e))
        };
        let chain_pem = read(cert.path().to_path_buf()).await?;
        let key_pem = read(key.path().to_path_buf()).await?;
        let not_after = super::super::certificates::leaf_not_after(&chain_pem)?;
        Ok(Issued {
            material: KeyMaterial { chain_pem, key_pem },
            not_after,
        })
    }

    async fn served(&self) -> Result<Vec<ServedPort>, DomainError> {
        let json = run("tailscale", &self.program, ["serve", "status", "--json"], QUICK).await?;
        super::serve_json::parse(json.as_bytes())
    }

    async fn ports_in_use(&self) -> Result<Vec<u16>, DomainError> {
        let json = run("tailscale", &self.program, ["serve", "status", "--json"], QUICK).await?;
        super::serve_json::ports(json.as_bytes())
    }

    async fn serve(&self, entry: &ServedPort) -> Result<(), DomainError> {
        let command = if entry.funnel { "funnel" } else { "serve" };
        let args = [
            command.to_owned(),
            "--bg".to_owned(),
            format!("--https={}", entry.port),
            format!("http://127.0.0.1:{}", entry.target_port),
        ];
        run("tailscale", &self.program, &args, QUICK).await.map(drop)
    }

    async fn unserve(&self, port: u16) -> Result<(), DomainError> {
        // Funnel first, then the handler; either may already be gone, so the
        // outcome is checked against the config instead of the exit codes.
        let https = format!("--https={port}");
        let _ = run(
            "tailscale",
            &self.program,
            ["funnel", https.as_str(), "off"],
            QUICK,
        )
        .await;
        let _ = run(
            "tailscale",
            &self.program,
            ["serve", https.as_str(), "off"],
            QUICK,
        )
        .await;
        if self.served().await?.iter().any(|s| s.port == port) {
            return Err(DomainError::external(
                "tailscale serve",
                format!("port {port} is still served"),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
