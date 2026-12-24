//! What the thumbnail adapters share: an outside program draws an untrusted file, given as its
//! standard input, and the picture is cached on disk.

use std::fs::Metadata;
use std::future::Future;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::Semaphore;

use super::jail::{Jail, io_error};
use super::thumbnail_cache::{cache_key, write_atomic};

/// Drawings at the same time per program; more would starve a Raspberry Pi.
const PARALLEL: usize = 2;
/// `nobody`: the drawing runs without rights to the disk when LarOS runs as root.
const NOBODY: u32 = 65_534;

/// Runs one drawing program over the files below a root.
#[derive(Debug, Clone)]
pub(super) struct Drawer {
    /// Names the program in errors.
    name: &'static str,
    jail: Jail,
    cache_dir: PathBuf,
    permits: Arc<Semaphore>,
    pub(super) program: PathBuf,
    pub(super) as_nobody: bool,
}

/// How long a program may draw and how big its picture may be.
pub(super) struct Limits {
    pub(super) time: Duration,
    pub(super) bytes: u64,
}

impl Drawer {
    /// Creates `cache_dir` if missing. Blocking: call at start-up.
    pub(super) fn open(name: &'static str, root: &Path, cache_dir: PathBuf) -> Result<Self, DomainError> {
        std::fs::create_dir_all(&cache_dir).map_err(|e| DomainError::external("thumbnail cache", e))?;
        Ok(Self {
            name,
            jail: Jail::open(root)?,
            cache_dir,
            permits: Arc::new(Semaphore::new(PARALLEL)),
            program: PathBuf::from(name),
            as_nobody: std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0),
        })
    }

    /// The real location of the regular file at `path`.
    pub(super) async fn source(&self, path: &RelativePath) -> Result<(PathBuf, Metadata), DomainError> {
        let real = self.jail.real(path).await?;
        let meta = tokio::fs::metadata(&real).await.map_err(|e| io_error(e, path))?;
        if !meta.is_file() {
            return Err(DomainError::Invalid(format!("{path} is not a file")));
        }
        Ok((real, meta))
    }

    /// The cached picture of `real`, or the one `draw` makes, cached as `.<extension>`.
    pub(super) async fn cached(
        &self,
        real: &Path,
        meta: &Metadata,
        extension: &str,
        draw: impl Future<Output = Result<Vec<u8>, DomainError>> + Send,
    ) -> Result<Vec<u8>, DomainError> {
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let key = cache_key(real, meta.len(), modified);
        let cached = self.cache_dir.join(format!("{key}.{extension}"));
        if let Ok(picture) = tokio::fs::read(&cached).await {
            return Ok(picture);
        }
        let _permit = self
            .permits
            .acquire()
            .await
            .map_err(|e| DomainError::external(self.name, e))?;
        // Another request may have drawn it while this one waited.
        if let Ok(picture) = tokio::fs::read(&cached).await {
            return Ok(picture);
        }
        let picture = draw.await?;
        if let Err(e) = write_atomic(&cached, &picture).await {
            tracing::warn!(error = %e, "could not cache a thumbnail");
        }
        Ok(picture)
    }

    /// Runs the program with `args` and `real` as its standard input; how it ended and what it
    /// printed.
    pub(super) async fn draw(
        &self,
        real: &Path,
        args: &[&str],
        limits: Limits,
    ) -> Result<(ExitStatus, Vec<u8>), DomainError> {
        let failed = |e| DomainError::external(self.name, e);
        let file = tokio::fs::File::open(real)
            .await
            .map_err(|e| DomainError::external("thumbnail source", e))?
            .into_std()
            .await;
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::from(file))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if self.as_nobody {
            command.uid(NOBODY).gid(NOBODY);
        }
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(self.name),
            _ => failed(e),
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| DomainError::external(self.name, "no output pipe"))?;
        let run = async {
            let mut picture = Vec::new();
            stdout
                .take(limits.bytes + 1)
                .read_to_end(&mut picture)
                .await
                .map_err(failed)?;
            // The pipe is closed here, so a program with more to print ends instead of waiting.
            let status = child.wait().await.map_err(failed)?;
            Ok::<_, DomainError>((status, picture))
        };
        let (status, picture) = tokio::time::timeout(limits.time, run)
            .await
            .map_err(|_| DomainError::external(self.name, "no answer in time"))??;
        if picture.len() as u64 > limits.bytes {
            return Err(DomainError::external(self.name, "picture too large"));
        }
        Ok((status, picture))
    }
}
