use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Context;
use lar_domain::updates::UpdateRepo;

/// Settings read once at start, all from `LAR_*` environment variables.
#[derive(Debug)]
pub struct Config {
    /// `LAR_ADDR`, default `0.0.0.0:3000`.
    pub addr: SocketAddr,
    /// `LAR_DATA_DIR`, default `./data`. Holds `lar.db`; production uses `/var/lib/lar`.
    pub data_dir: PathBuf,
    /// `LAR_WEB_DIR`, default `web/dist`. The built web UI, served for every non-API path.
    pub web_dir: PathBuf,
    /// `LAR_HTTPS_ADDR`, default empty (no HTTPS). Production uses `0.0.0.0:443`.
    pub https_addr: Option<SocketAddr>,
    /// `LAR_FILES_ROOT`, default `./data/files`. Everything the files feature can reach; production uses `/DATA`.
    pub files_root: PathBuf,
    /// `LAR_STORE_URL`, default the Compose app store release zip. A `.zip` or `.tar.gz` in the Compose format.
    pub store_url: String,
    /// `LAR_APPS_PUID` and `LAR_APPS_PGID`, default `1000`: the user and group
    /// apps write their files as (`$PUID`/`$PGID` in compose files).
    pub apps_puid: u32,
    pub apps_pgid: u32,
    /// `LAR_SAMBA_CONF`, default `./data/samba/lar.conf`. LarOS's Samba include file,
    /// rewritten from the database; production uses `/etc/samba/lar.conf`.
    pub samba_conf: PathBuf,
    /// `LAR_LEGACY_ENV`, default `/opt/home-server/.env`. Where an existing install to migrate from keeps its settings.
    pub homeio_env: PathBuf,
    /// `LAR_TRIAL`, default off; `1` or `true` turns it on. LarOS runs next to
    /// the previous installation, so actions that change the whole machine are refused.
    pub trial: bool,
    /// `LAR_VMS_DIR`, default `/var/lib/libvirt/images/lar`. Where LarOS keeps
    /// virtual machine disks: under libvirt's own images folder, whose
    /// permissions already let QEMU read them. Only disks in it are ever deleted.
    pub vms_dir: PathBuf,
    /// `LAR_UPDATE_REPO`, default `lucasromanomr/lar.os`. The GitHub repository
    /// LarOS updates itself from; empty turns updates off.
    pub update_repo: Option<UpdateRepo>,
}

impl Config {
    /// Reads every setting from the process environment.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Builds the settings from `lookup`, which answers a variable's value or
    /// `None` when unset. Split from [`Config::from_env`] so tests need not
    /// change the process environment.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let var = |k: &str, d: &str| lookup(k).unwrap_or_else(|| d.to_owned());
        Ok(Self {
            addr: var("LAR_ADDR", "0.0.0.0:3000")
                .parse()
                .context("LAR_ADDR must look like 0.0.0.0:3000")?,
            data_dir: var("LAR_DATA_DIR", "./data").into(),
            https_addr: match var("LAR_HTTPS_ADDR", "").trim() {
                "" => None,
                addr => Some(
                    addr.parse()
                        .context("LAR_HTTPS_ADDR must look like 0.0.0.0:443")?,
                ),
            },
            web_dir: var("LAR_WEB_DIR", "web/dist").into(),
            files_root: var("LAR_FILES_ROOT", "./data/files").into(),
            store_url: var(
                "LAR_STORE_URL",
                "https://github.com/IceWhaleTech/CasaOS-AppStore/releases/latest/download/main.zip",
            ),
            apps_puid: var("LAR_APPS_PUID", "1000")
                .parse()
                .context("LAR_APPS_PUID must be a number")?,
            apps_pgid: var("LAR_APPS_PGID", "1000")
                .parse()
                .context("LAR_APPS_PGID must be a number")?,
            samba_conf: var("LAR_SAMBA_CONF", "./data/samba/lar.conf").into(),
            homeio_env: lookup("LAR_LEGACY_ENV")
                .unwrap_or_else(|| var("LAR_HOMEIO_ENV", "/opt/home-server/.env"))
                .into(),
            trial: is_on(&var("LAR_TRIAL", "")),
            vms_dir: var("LAR_VMS_DIR", "/var/lib/libvirt/images/lar").into(),
            update_repo: UpdateRepo::parse(&var("LAR_UPDATE_REPO", "lucasromanomr/lar.os"))
                .context("LAR_UPDATE_REPO must look like owner/name, or be empty")?,
        })
    }
}

/// Whether a switch variable is on: `1` or `true` (any case), spaces ignored.
fn is_on(value: &str) -> bool {
    let value = value.trim();
    value == "1" || value.eq_ignore_ascii_case("true")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::HashMap;

    use super::{Config, is_on};

    fn config(vars: &[(&str, &str)]) -> anyhow::Result<Config> {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_lookup(|k| vars.get(k).cloned())
    }

    #[test]
    fn defaults_work_for_development() {
        let c = config(&[]).unwrap();
        assert_eq!(c.addr.to_string(), "0.0.0.0:3000");
        assert_eq!(c.https_addr, None);
        assert_eq!(c.data_dir.to_str(), Some("./data"));
        assert_eq!(c.files_root.to_str(), Some("./data/files"));
        assert_eq!(c.samba_conf.to_str(), Some("./data/samba/lar.conf"));
        assert_eq!((c.apps_puid, c.apps_pgid), (1000, 1000));
        assert!(c.store_url.ends_with(".zip"));
        assert!(!c.trial);
        assert_eq!(c.vms_dir.to_str(), Some("/var/lib/libvirt/images/lar"));
    }

    #[test]
    fn variables_override_the_defaults() {
        let c = config(&[
            ("LAR_ADDR", "127.0.0.1:8080"),
            ("LAR_HTTPS_ADDR", " 0.0.0.0:443 "),
            ("LAR_FILES_ROOT", "/DATA"),
            ("LAR_APPS_PUID", "33"),
            ("LAR_APPS_PGID", "44"),
            ("LAR_TRIAL", "true"),
        ])
        .unwrap();
        assert_eq!(c.addr.to_string(), "127.0.0.1:8080");
        assert_eq!(c.https_addr.map(|a| a.port()), Some(443));
        assert_eq!(c.files_root.to_str(), Some("/DATA"));
        assert_eq!((c.apps_puid, c.apps_pgid), (33, 44));
        assert!(c.trial);
    }

    #[test]
    fn blank_https_address_means_no_https() {
        assert_eq!(config(&[("LAR_HTTPS_ADDR", "  ")]).unwrap().https_addr, None);
    }

    #[test]
    fn malformed_values_stop_the_start_with_the_variable_named() {
        for (key, value) in [
            ("LAR_ADDR", "localhost"),
            ("LAR_HTTPS_ADDR", "443"),
            ("LAR_APPS_PUID", "-1"),
            ("LAR_APPS_PGID", "admin"),
        ] {
            let err = config(&[(key, value)]).unwrap_err();
            assert!(err.to_string().contains(key), "{key}: {err}");
        }
    }

    #[test]
    fn switches_accept_one_and_true_only() {
        assert!(is_on("1"));
        assert!(is_on(" TRUE "));
        assert!(!is_on(""));
        assert!(!is_on("0"));
        assert!(!is_on("yes"));
    }
}
