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
    /// `LAR_STORE_URL`, default the CasaOS app store release zip. A `.zip` or `.tar.gz` in the CasaOS format.
    pub store_url: String,
    /// `LAR_APPS_PUID` and `LAR_APPS_PGID`, default `1000`: the user and group
    /// apps write their files as (`$PUID`/`$PGID` in compose files).
    pub apps_puid: u32,
    pub apps_pgid: u32,
    /// `LAR_SAMBA_CONF`, default `./data/samba/lar.conf`. LarOS's Samba include file,
    /// rewritten from the database; production uses `/etc/samba/lar.conf`.
    pub samba_conf: PathBuf,
    /// `LAR_HOMEIO_ENV`, default `/opt/home-server/.env`. Where a Home io install to migrate from keeps its settings.
    pub homeio_env: PathBuf,
    /// `LAR_TRIAL`, default off; `1` or `true` turns it on. LarOS runs next to
    /// Home io, so actions that change the whole machine are refused.
    pub trial: bool,
    /// `LAR_UPDATE_REPO`, default `lucasromanomr/lar.os`. The GitHub repository
    /// LarOS updates itself from; empty turns updates off.
    pub update_repo: Option<UpdateRepo>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let var = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_owned());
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
            homeio_env: var("LAR_HOMEIO_ENV", "/opt/home-server/.env").into(),
            trial: is_on(&var("LAR_TRIAL", "")),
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
    use super::is_on;

    #[test]
    fn switches_accept_one_and_true_only() {
        assert!(is_on("1"));
        assert!(is_on(" TRUE "));
        assert!(!is_on(""));
        assert!(!is_on("0"));
        assert!(!is_on("yes"));
    }
}
