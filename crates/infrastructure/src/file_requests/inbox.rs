//! Linux unnamed files stay invisible even if a connection drops or LarOS exits.
use lar_domain::{
    DomainError,
    file_requests::{FileRequest, missing},
    files::{ByteStream, FileName},
};
use rustix::fs::{AtFlags, CWD, Mode, OFlags, linkat, open, openat};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::io::StreamReader;

pub(super) struct Staged {
    folder: File,
    file: File,
}

fn failure(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("private inbox", e)
}

fn nonce() -> Result<String, DomainError> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(failure)?;
    Ok(format!("{:016x}", u64::from_be_bytes(bytes)))
}

fn directory(path: &Path) -> Result<(File, String), DomainError> {
    let fd = open(
        path,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY,
        Mode::empty(),
    )
    .map_err(|_| missing())?;
    let file = File::from(fd);
    let meta = file.metadata().map_err(failure)?;
    Ok((file, format!("{}:{}", meta.dev(), meta.ino())))
}

fn anonymous(dir: &File) -> Result<File, DomainError> {
    openat(
        dir,
        ".",
        OFlags::TMPFILE | OFlags::CLOEXEC | OFlags::WRONLY,
        Mode::from_raw_mode(0o600),
    )
    .map(File::from)
    .map_err(|_| DomainError::Unavailable("private inbox storage"))
}

pub(super) async fn create(root: &Path) -> Result<(String, String), DomainError> {
    let folder = format!("Inbox-{}", nonce()?);
    let path = root.join(&folder);
    tokio::task::spawn_blocking(move || {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(failure)?;
        let (dir, identity) = directory(&path)?;
        if let Err(e) = anonymous(&dir) {
            let _ = std::fs::remove_dir(path);
            return Err(e);
        }
        Ok((folder, identity))
    })
    .await
    .map_err(failure)?
}

pub(super) async fn stage(
    root: &Path,
    request: &FileRequest,
    size: i64,
    body: ByteStream,
) -> Result<Staged, DomainError> {
    let path = root.join(request.folder.as_str());
    let identity = request.identity.clone();
    let (folder, file) = open_inbox(path.clone(), identity.clone()).await?;
    let mut file = tokio::fs::File::from_std(file);
    let len = u64::try_from(size).map_err(failure)?;
    let mut stream = StreamReader::new(body).take(len.saturating_add(1));
    let copied = tokio::io::copy(&mut stream, &mut file).await.map_err(failure)?;
    if copied != len {
        return Err(DomainError::Invalid("incomplete upload".into()));
    }
    file.flush().await.map_err(failure)?;
    file.sync_all().await.map_err(failure)?;
    // A moved, replaced or removed inbox stops receiving files.
    let (_, current) = tokio::task::spawn_blocking(move || directory(&path))
        .await
        .map_err(failure)??;
    if current != identity {
        return Err(missing());
    }
    Ok(Staged {
        folder,
        file: file.into_std().await,
    })
}

async fn open_inbox(path: PathBuf, identity: String) -> Result<(File, File), DomainError> {
    tokio::task::spawn_blocking(move || {
        let (folder, current) = directory(&path)?;
        if current != identity {
            return Err(missing());
        }
        let file = anonymous(&folder)?;
        Ok((folder, file))
    })
    .await
    .map_err(failure)?
}

impl Staged {
    pub(super) async fn publish(self, name: FileName) -> Result<(), DomainError> {
        tokio::task::spawn_blocking(move || {
            crate::files::upload_tags::apply(
                &self.folder,
                &self.file,
                &name,
                lar_domain::files::UploadTagScope::Owner,
                None,
            );
            let origin = format!("/proc/self/fd/{}", self.file.as_raw_fd());
            let dest = format!("{}-{name}", nonce()?);
            // linkat refuses to replace any existing entry, including symlinks.
            linkat(CWD, origin, &self.folder, dest, AtFlags::SYMLINK_FOLLOW).map_err(failure)
        })
        .await
        .map_err(failure)?
    }
}
