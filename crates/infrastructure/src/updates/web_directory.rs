//! Linux web OTA. Keep staging, the bundled fallback and the served tree on one volume.

mod extract;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{PackageFetcher, PackageRef, Progress, UpdateError, WebInstaller};
use rustix::fs::{CWD, RenameFlags, renameat_with};

use super::HttpPackageFetcher;

/// A standard installation with its own private sibling directory for rollback.
#[derive(Debug, Clone)]
pub struct WebDirectory {
    live: PathBuf,
    version: String,
}

impl WebDirectory {
    /// Custom web roots, including development builds, remain unmanaged.
    pub fn system(web: &Path, version: &str) -> Option<Self> {
        if web != Path::new("/opt/lar/web") || std::env::current_exe().ok()? != Path::new("/opt/lar/bin/lar")
        {
            return None;
        }
        Some(Self {
            live: web.into(),
            version: version.into(),
        })
    }

    fn original(&self) -> PathBuf {
        self.live.with_file_name("web.bundled")
    }

    fn check_original(&self) -> Result<(), DomainError> {
        let original = self.original();
        if original.is_symlink()
            || read_revision(
                &fs::read_to_string(original.join(MARKER)).map_err(io)?,
                &self.version,
            )? != 0
        {
            return Err(UpdateError::not_installable("invalid original interface"));
        }
        extract::validate(&original)
    }

    fn publish(&self, archive: &Path, top: &str, revision: u32) -> Result<(), DomainError> {
        let staged = tempfile::Builder::new()
            .prefix(".web-")
            .tempdir_in(
                self.live
                    .parent()
                    .ok_or_else(|| UpdateError::not_installable("no web parent"))?,
            )
            .map_err(io)?;
        extract::unpack(archive, top, staged.path())?;
        let marker = fs::read_to_string(staged.path().join(MARKER)).map_err(UpdateError::package_invalid)?;
        if read_revision(&marker, &self.version)? != revision || revision == 0 {
            return Err(UpdateError::package_invalid("wrong web revision"));
        }
        let installed = read_revision(
            &fs::read_to_string(self.live.join(MARKER)).map_err(io)?,
            &self.version,
        )?;
        if installed >= revision {
            return Err(UpdateError::not_available());
        }
        if installed != 0 {
            self.check_original()?;
            return exchange(&self.live, staged.path());
        }
        // At the instant the first OTA goes live, the old directory becomes the fallback.
        extract::validate(&self.live)?;
        let original = self.original();
        if original.try_exists().map_err(io)? {
            // Only replace a fallback we own, including one left by an older server version.
            if original.is_symlink() || !original.join(MARKER).is_file() {
                return Err(UpdateError::not_installable("unmanaged fallback directory"));
            }
            fs::remove_dir_all(&original).map_err(io)?;
        }
        fs::rename(staged.path(), &original).map_err(io)?;
        exchange(&self.live, &original)
    }
}

const MARKER: &str = "lar-web-version.txt";

fn read_revision(text: &str, version: &str) -> Result<u32, DomainError> {
    text.trim_end()
        .split_once(' ')
        .filter(|(server, _)| *server == version)
        .and_then(|(_, number)| number.parse().ok())
        .ok_or_else(|| UpdateError::package_invalid("incompatible web version"))
}

fn io(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("web update", e)
}

fn exchange(live: &Path, other: &Path) -> Result<(), DomainError> {
    renameat_with(CWD, live, CWD, other, RenameFlags::EXCHANGE).map_err(io)
}

/// Web installs finish in the request. They never write to the full install journal.
struct Silent;

#[async_trait]
impl Progress for Silent {
    async fn downloaded(&mut self, _: u8) -> Result<(), DomainError> {
        Ok(())
    }
    async fn verifying(&mut self) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl WebInstaller for WebDirectory {
    async fn revision(&self) -> Result<u32, DomainError> {
        if !tokio::fs::symlink_metadata(&self.live)
            .await
            .map_err(io)?
            .is_dir()
        {
            return Err(UpdateError::not_installable("expected a web directory"));
        }
        let text = tokio::fs::read_to_string(self.live.join(MARKER))
            .await
            .map_err(io)?;
        read_revision(&text, &self.version)
    }

    async fn install(&self, revision: u32, package: &PackageRef) -> Result<(), DomainError> {
        let scratch = tokio::task::spawn_blocking(tempfile::tempdir)
            .await
            .map_err(io)?
            .map_err(io)?;
        let fetcher = HttpPackageFetcher::with_limit(scratch.path(), 32 * 1024 * 1024)?;
        let archive = fetcher.fetch(package, &mut Silent).await?;
        let top = package.top_dir.clone();
        let web = self.clone();
        tokio::task::spawn_blocking(move || {
            let _scratch = scratch;
            web.publish(&archive, &top, revision)
        })
        .await
        .map_err(io)?
    }

    async fn restore(&self) -> Result<(), DomainError> {
        let web = self.clone();
        tokio::task::spawn_blocking(move || {
            web.check_original()?;
            exchange(&web.live, &web.original())
        })
        .await
        .map_err(io)?
    }
}
