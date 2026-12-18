use std::fs::{File, Metadata};
use std::io::{self, Read, Seek, Write};
use std::os::unix::fs::MetadataExt;
use std::time::SystemTime;

use lar_domain::automations::ArchiveCounts;
use rustix::fs::{AtFlags, CWD, Mode, OFlags, linkat, openat};
use sha2::{Digest, Sha256};

use super::tree::{child, pinned};

fn read_file(parent: &File, name: &str) -> io::Result<File> {
    let file = child(parent, name, OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOCTTY)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

/// Check path identity as well as content metadata, including same-size edits.
pub(super) fn unchanged(parent: &File, name: &str, before: &Metadata) -> io::Result<()> {
    let after = child(parent, name, OFlags::PATH)?.metadata()?;
    if after.dev() != before.dev()
        || after.ino() != before.ino()
        || after.len() != before.len()
        || after.modified()? != before.modified()?
        || after.ctime() != before.ctime()
        || after.ctime_nsec() != before.ctime_nsec()
        || after.nlink() != 1
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn stream(file: &File, length: u64, mut out: impl Write) -> io::Result<[u8; 32]> {
    let mut src = file.take(length.saturating_add(1));
    let mut bytes = 0;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 128 * 1024];
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        out.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
    }
    if bytes != length {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(hash.finalize().into())
}

pub(super) fn one(
    source: &File,
    target: &File,
    name: &str,
    cutoff: SystemTime,
    counts: &mut ArchiveCounts,
) -> io::Result<()> {
    let file = read_file(source, name)?;
    let meta = file.metadata()?;
    if meta.nlink() != 1 || meta.modified()? > cutoff {
        return Ok(());
    }
    match read_file(target, name) {
        Ok(existing) => {
            let before = existing.metadata()?;
            if before.nlink() != 1
                || before.len() != meta.len()
                || stream(&file, meta.len(), io::sink())? != stream(&existing, before.len(), io::sink())?
            {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            unchanged(target, name, &before)?;
            unchanged(source, name, &meta)?;
            counts.existing += 1;
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            // No public staging name. A dropped descriptor discards an incomplete copy.
            let mut staged = File::from(openat(
                target,
                ".",
                OFlags::TMPFILE | OFlags::RDWR | OFlags::CLOEXEC,
                Mode::from_raw_mode(0o600),
            )?);
            let hash = stream(&file, meta.len(), &staged)?;
            staged.sync_all()?;
            staged.rewind()?;
            if stream(&staged, meta.len(), io::sink())? != hash {
                return Err(io::ErrorKind::InvalidData.into());
            }
            unchanged(source, name, &meta)?;
            // linkat atomically fails if ANY entry appeared at the target.
            linkat(CWD, pinned(&staged), target, name, AtFlags::SYMLINK_FOLLOW)?;
            target.sync_all()?;
            counts.copied += 1;
            Ok(())
        }
        Err(e) => Err(e),
    }
}
