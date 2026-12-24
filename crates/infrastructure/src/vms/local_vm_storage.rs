//! [`VmStorage`] on the local disk: one folder per machine under the VMs
//! folder, `qemu-img` for disks, ISOs resolved inside the files root.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::vms::{HostArch, ProgressFn, ReadyImage, VmName, VmStorage};

use super::ready_images;
use crate::command;
use crate::files::jail::Jail;

const DISK: &str = "disk.qcow2";
/// Unpacking a 1 GB image on a Pi takes a few minutes.
const UNPACK: Duration = Duration::from_secs(30 * 60);
const QUICK: Duration = Duration::from_secs(60);

/// Machine disks under `dir`, installers from the files root.
#[derive(Debug, Clone)]
pub struct LocalVmStorage {
    dir: PathBuf,
    files: Jail,
    qemu_img: PathBuf,
    xz: PathBuf,
    latest_release: String,
}

impl LocalVmStorage {
    /// Blocking: resolves the files root once at start-up.
    pub fn open(dir: PathBuf, files_root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            dir,
            files: Jail::open(files_root)?,
            qemu_img: "qemu-img".into(),
            xz: "xz".into(),
            latest_release: ready_images::HAOS_LATEST.to_owned(),
        })
    }

    /// For tests: other programs and another release endpoint.
    #[cfg(test)]
    pub(super) fn with_tools(mut self, qemu_img: PathBuf, xz: PathBuf, latest: String) -> Self {
        self.qemu_img = qemu_img;
        self.xz = xz;
        self.latest_release = latest;
        self
    }

    /// The machine's folder, made if missing.
    async fn folder(&self, name: &VmName) -> Result<PathBuf, DomainError> {
        let dir = self.dir.join(name.as_str());
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| DomainError::external("vm folder", e))?;
        Ok(dir)
    }

    async fn qemu_img(&self, args: &[&str], limit: Duration) -> Result<String, DomainError> {
        command::run("qemu-img", &self.qemu_img, args, limit).await
    }

    /// Grows `disk` to `gib` when it is smaller; never shrinks it.
    pub(super) async fn grow(&self, disk: &Path, gib: u32) -> Result<(), DomainError> {
        let file = disk.to_string_lossy();
        let info = self.qemu_img(&["info", "--output=json", &file], QUICK).await?;
        let size = serde_json::from_str::<serde_json::Value>(&info)
            .ok()
            .and_then(|v| v["virtual-size"].as_u64())
            .unwrap_or(0);
        if size < u64::from(gib) << 30 {
            self.qemu_img(&["resize", &file, &format!("{gib}G")], QUICK)
                .await?;
        }
        Ok(())
    }
}

fn download_failed(reason: impl std::fmt::Display) -> DomainError {
    DomainError::unavailable_rule("vm_image_download_failed", format!("download failed: {reason}"))
}

#[async_trait]
impl VmStorage for LocalVmStorage {
    async fn iso(&self, path: &RelativePath) -> Result<PathBuf, DomainError> {
        let real = self.files.real(path).await?;
        let is_iso = real.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso"));
        let is_file = tokio::fs::metadata(&real).await.is_ok_and(|m| m.is_file());
        if !is_iso || !is_file {
            return Err(DomainError::invalid(
                "vm_iso_invalid",
                format!("{path} is not an ISO file"),
            ));
        }
        Ok(real)
    }

    async fn blank_disk(&self, name: &VmName, gib: u32) -> Result<PathBuf, DomainError> {
        let disk = self.folder(name).await?.join(DISK);
        let file = disk.to_string_lossy();
        self.qemu_img(&["create", "-f", "qcow2", &file, &format!("{gib}G")], QUICK)
            .await?;
        Ok(disk)
    }

    async fn image_disk(
        &self,
        name: &VmName,
        image: ReadyImage,
        arch: &HostArch,
        gib: u32,
        progress: ProgressFn<'_>,
        unpacking: &(dyn Fn() + Send + Sync),
    ) -> Result<PathBuf, DomainError> {
        let folder = self.folder(name).await?;
        let http = super::http::client()?;
        let release = http
            .get(&self.latest_release)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(download_failed)?
            .json::<ready_images::Release>()
            .await
            .map_err(download_failed)?;
        let url = ready_images::pick(&release, image, arch)?;
        let packed = folder.join("image.qcow2.xz");
        super::http::download(&http, &url, &packed, progress).await?;
        unpacking();
        let packed_arg = packed.to_string_lossy();
        command::run("xz", &self.xz, ["-d", "-f", "-T0", packed_arg.as_ref()], UNPACK).await?;
        let disk = folder.join(DISK);
        tokio::fs::rename(folder.join("image.qcow2"), &disk)
            .await
            .map_err(|e| DomainError::external("vm image", e))?;
        self.grow(&disk, gib).await?;
        Ok(disk)
    }

    async fn discard(&self, name: &VmName) {
        let dir = self.dir.join(name.as_str());
        if let Err(e) = tokio::fs::remove_dir_all(&dir).await
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(error = %e, dir = %dir.display(), "could not clean up a half-made machine");
        }
    }
}
