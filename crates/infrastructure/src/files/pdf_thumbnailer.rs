//! First-page thumbnails of PDFs, drawn by Poppler's `pdftoppm` and cached on disk.

use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, THUMBNAIL_SIZE, Thumbnailer};
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::Semaphore;

use super::jail::{Jail, io_error};

const PROGRAM: &str = "pdftoppm";
/// Bigger PDFs keep their icon: `pdftoppm` reads all of standard input into memory.
const MAX_PDF_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PNG_BYTES: u64 = 4 * 1024 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(20);
/// Drawings at the same time; more would starve a Raspberry Pi.
const PARALLEL: usize = 2;
/// `nobody`: the drawing runs without rights to the disk when LarOS runs as root.
const NOBODY: u32 = 65_534;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Thumbnails of the files under the root, cached in `cache_dir`.
#[derive(Debug, Clone)]
pub struct PdftoppmThumbnailer {
    jail: Jail,
    cache_dir: PathBuf,
    permits: Arc<Semaphore>,
    program: PathBuf,
    as_nobody: bool,
}

impl PdftoppmThumbnailer {
    /// Creates `cache_dir` if missing. Blocking: call at start-up.
    pub fn open(root: &Path, cache_dir: PathBuf) -> Result<Self, DomainError> {
        std::fs::create_dir_all(&cache_dir).map_err(|e| DomainError::external("thumbnail cache", e))?;
        let as_nobody = std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0);
        Ok(Self {
            jail: Jail::open(root)?,
            cache_dir,
            permits: Arc::new(Semaphore::new(PARALLEL)),
            program: PathBuf::from(PROGRAM),
            as_nobody,
        })
    }

    async fn render(&self, real: &Path) -> Result<Vec<u8>, DomainError> {
        let file = tokio::fs::File::open(real)
            .await
            .map_err(|e| DomainError::external("thumbnail source", e))?
            .into_std()
            .await;
        let size = THUMBNAIL_SIZE.to_string();
        let mut command = Command::new(&self.program);
        command
            .args([
                "-png",
                "-f",
                "1",
                "-l",
                "1",
                "-scale-to",
                &size,
                "-singlefile",
                "-",
            ])
            .env("LC_ALL", "C")
            .stdin(Stdio::from(file))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if self.as_nobody {
            command.uid(NOBODY).gid(NOBODY);
        }
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DomainError::Unavailable(PROGRAM),
            _ => DomainError::external(PROGRAM, e),
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| DomainError::external(PROGRAM, "no output pipe"))?;
        let run = async {
            let mut png = Vec::new();
            stdout
                .take(MAX_PNG_BYTES + 1)
                .read_to_end(&mut png)
                .await
                .map_err(|e| DomainError::external(PROGRAM, e))?;
            let status = child
                .wait()
                .await
                .map_err(|e| DomainError::external(PROGRAM, e))?;
            Ok::<_, DomainError>((status, png))
        };
        let (status, png) = tokio::time::timeout(TIME_LIMIT, run)
            .await
            .map_err(|_| DomainError::external(PROGRAM, "no answer in time"))??;
        if png.len() as u64 > MAX_PNG_BYTES {
            return Err(DomainError::external(PROGRAM, "picture too large"));
        }
        if !status.success() || !png.starts_with(PNG_SIGNATURE) {
            return Err(DomainError::Invalid("the PDF could not be drawn".into()));
        }
        Ok(png)
    }
}

#[async_trait]
impl Thumbnailer for PdftoppmThumbnailer {
    async fn pdf_first_page(&self, path: &RelativePath) -> Result<Vec<u8>, DomainError> {
        let real = self.jail.real(path).await?;
        let meta = tokio::fs::metadata(&real).await.map_err(|e| io_error(e, path))?;
        if !meta.is_file() {
            return Err(DomainError::Invalid(format!("{path} is not a file")));
        }
        if meta.len() > MAX_PDF_BYTES {
            return Err(DomainError::Invalid(
                "the PDF is too large for a thumbnail".into(),
            ));
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let cached = self
            .cache_dir
            .join(format!("{}.png", cache_key(&real, meta.len(), modified)));
        if let Ok(png) = tokio::fs::read(&cached).await {
            return Ok(png);
        }
        let _permit = self
            .permits
            .acquire()
            .await
            .map_err(|e| DomainError::external(PROGRAM, e))?;
        // Another request may have drawn it while this one waited.
        if let Ok(png) = tokio::fs::read(&cached).await {
            return Ok(png);
        }
        let png = self.render(&real).await?;
        if let Err(e) = write_atomic(&cached, &png).await {
            tracing::warn!(error = %e, "could not cache a thumbnail");
        }
        Ok(png)
    }
}

/// SHA-256 of the real path, size and modification time: any change gives a new key.
fn cache_key(real: &Path, len: u64, modified: Option<Duration>) -> String {
    let mut hash = Sha256::new();
    hash.update(real.as_os_str().as_bytes());
    hash.update([0]);
    hash.update(len.to_le_bytes());
    hash.update(modified.map_or(0, |d| d.as_nanos()).to_le_bytes());
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

async fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // A name of its own, so two requests drawing the same page never write one file.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = target.with_extension(format!("{}.tmp", NEXT.fetch_add(1, Ordering::Relaxed)));
    tokio::fs::write(&temp, bytes).await?;
    tokio::fs::rename(&temp, target).await
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

    /// A root with `doc.pdf` and a stand-in `pdftoppm` that logs each run and prints `PNG`
    /// (or fails when `ok` is false).
    fn world(ok: bool) -> (tempfile::TempDir, PdftoppmThumbnailer) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("files");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("doc.pdf"), b"%PDF-1.4").unwrap();
        std::fs::create_dir(root.join("folder.pdf")).unwrap();
        let script = dir.path().join("pdftoppm");
        let log = dir.path().join("runs");
        let body = if ok {
            r"printf '\211PNG\r\n\032\nfake'"
        } else {
            "exit 1"
        };
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\ncat >/dev/null\necho run >> '{}'\n{body}\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut thumbnailer = PdftoppmThumbnailer::open(&root, dir.path().join("cache")).unwrap();
        thumbnailer.program = script;
        thumbnailer.as_nobody = false;
        (dir, thumbnailer)
    }

    fn runs(dir: &tempfile::TempDir) -> usize {
        std::fs::read_to_string(dir.path().join("runs")).map_or(0, |s| s.lines().count())
    }

    fn doc() -> RelativePath {
        RelativePath::parse("doc.pdf").unwrap()
    }

    #[tokio::test]
    async fn draws_once_then_serves_the_cache() {
        let (dir, thumbnailer) = world(true);
        assert_eq!(thumbnailer.pdf_first_page(&doc()).await.unwrap(), PNG);
        assert_eq!(thumbnailer.pdf_first_page(&doc()).await.unwrap(), PNG);
        assert_eq!(runs(&dir), 1);
    }

    #[tokio::test]
    async fn draws_again_after_the_file_changes() {
        let (dir, thumbnailer) = world(true);
        thumbnailer.pdf_first_page(&doc()).await.unwrap();
        std::fs::write(dir.path().join("files/doc.pdf"), b"%PDF-1.7 longer").unwrap();
        thumbnailer.pdf_first_page(&doc()).await.unwrap();
        assert_eq!(runs(&dir), 2);
    }

    #[tokio::test]
    async fn a_failed_drawing_is_invalid_and_not_cached() {
        let (dir, thumbnailer) = world(false);
        let err = thumbnailer.pdf_first_page(&doc()).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert_eq!(std::fs::read_dir(dir.path().join("cache")).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn refuses_folders_missing_files_and_huge_files() {
        let (dir, thumbnailer) = world(true);
        let folder = RelativePath::parse("folder.pdf").unwrap();
        assert!(matches!(
            thumbnailer.pdf_first_page(&folder).await,
            Err(DomainError::Invalid(_))
        ));
        let missing = RelativePath::parse("gone.pdf").unwrap();
        assert!(matches!(
            thumbnailer.pdf_first_page(&missing).await,
            Err(DomainError::NotFound(_))
        ));
        let big = std::fs::File::create(dir.path().join("files/big.pdf")).unwrap();
        big.set_len(MAX_PDF_BYTES + 1).unwrap();
        let big = RelativePath::parse("big.pdf").unwrap();
        assert!(matches!(
            thumbnailer.pdf_first_page(&big).await,
            Err(DomainError::Invalid(_))
        ));
        assert_eq!(runs(&dir), 0);
    }

    #[tokio::test]
    async fn missing_program_is_unavailable() {
        let (_dir, mut thumbnailer) = world(true);
        thumbnailer.program = PathBuf::from("lar-no-such-pdftoppm");
        let err = thumbnailer.pdf_first_page(&doc()).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(PROGRAM)));
    }

    /// A one-page PDF with a filled rectangle, built with correct xref offsets.
    fn tiny_pdf() -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Contents 4 0 R >>",
            "<< /Length 26 >>\nstream\n0 0 1 rg 20 20 260 360 re f\nendstream",
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", i + 1).bytes());
        }
        let xref = pdf.len();
        pdf.extend(b"xref\n0 5\n0000000000 65535 f \n");
        for offset in offsets {
            pdf.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        pdf.extend(format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes());
        pdf
    }

    /// Runs the real Poppler when this machine has it (as `nobody` when the tests run as root).
    #[tokio::test]
    async fn real_pdftoppm_draws_a_png() {
        if std::process::Command::new(PROGRAM).arg("-v").output().is_err() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("doc.pdf"), tiny_pdf()).unwrap();
        let thumbnailer = PdftoppmThumbnailer::open(dir.path(), dir.path().join(".cache")).unwrap();
        let png = thumbnailer.pdf_first_page(&doc()).await.unwrap();
        assert!(png.starts_with(PNG_SIGNATURE));
    }

    #[test]
    fn cache_keys_change_with_size_and_time() {
        let path = Path::new("/DATA/a.pdf");
        let key = cache_key(path, 1, Some(Duration::from_secs(5)));
        assert_eq!(key.len(), 64);
        assert_ne!(key, cache_key(path, 2, Some(Duration::from_secs(5))));
        assert_ne!(key, cache_key(path, 1, Some(Duration::from_secs(6))));
        assert_ne!(
            key,
            cache_key(Path::new("/DATA/b.pdf"), 1, Some(Duration::from_secs(5)))
        );
    }
}
