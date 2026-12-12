use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use lar_domain::automations::{ArchiveCounts, ArchiveRule};
use rustix::fs::{Mode, OFlags, ResolveFlags, mkdirat, openat, openat2};
use rustix::io::Errno;

const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 16;

pub(super) fn pinned(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

pub(super) fn child(dir: &File, name: &str, flags: OFlags) -> io::Result<File> {
    let resolve = ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV;
    Ok(File::from(openat2(
        dir,
        name,
        flags | OFlags::CLOEXEC,
        Mode::empty(),
        resolve,
    )?))
}

fn folder(dir: &File, name: &str, create: bool) -> io::Result<File> {
    if create {
        match mkdirat(dir, name, Mode::from_raw_mode(0o700)) {
            Ok(()) | Err(Errno::EXIST) => (),
            Err(e) => return Err(e.into()),
        }
    }
    let opened = child(dir, name, OFlags::DIRECTORY | OFlags::RDONLY)?;
    check_directory(&opened)?;
    Ok(opened)
}

// Also guard against unregistered repositories (for instance on a previously used disk).
fn check_directory(dir: &File) -> io::Result<()> {
    let root = pinned(dir);
    if root.join(".git").try_exists()?
        || root.join(".restic").try_exists()?
        || (root.join("config").try_exists()? && root.join("keys").try_exists()?)
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn overlaps(path: &Path, excluded: &Path) -> bool {
    path.starts_with(excluded) || excluded.starts_with(path)
}

pub(super) fn run(
    root: &Path,
    mount: &Path,
    dev: &Path,
    excluded: &[PathBuf],
    rule: &ArchiveRule,
) -> io::Result<ArchiveCounts> {
    let source = root.join(rule.source());
    let target = mount.join("LarOS Archive").join(rule.source());
    for path in excluded {
        let resolved = path.canonicalize().unwrap_or_else(|_| path.clone());
        if [path, &resolved]
            .iter()
            .any(|p| overlaps(&source, p) || overlaps(&target, p))
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    let root = File::open(root)?;
    let volumes = child(&root, "Volumes", OFlags::RDONLY | OFlags::DIRECTORY)?;
    // This is the only step allowed to cross a mount.
    let disk = File::from(openat(
        &volumes,
        rule.volume(),
        OFlags::CLOEXEC | OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW,
        Mode::empty(),
    )?);
    let block = dev.metadata()?;
    let mounted = disk.metadata()?.dev();
    if !block.file_type().is_block_device() || block.rdev() != mounted || mounted == root.metadata()?.dev() {
        return Err(io::ErrorKind::NotFound.into());
    }
    check_directory(&disk)?;
    transfer(root, disk, rule, SystemTime::now())
}

pub(super) fn transfer(
    mut source: File,
    disk: File,
    rule: &ArchiveRule,
    now: SystemTime,
) -> io::Result<ArchiveCounts> {
    let age = Duration::from_secs(u64::from(rule.days()) * 86400);
    let cutoff = now.checked_sub(age).ok_or(io::ErrorKind::InvalidInput)?;
    for part in rule.source().split('/') {
        source = folder(&source, part, false)?;
    }
    let mut target = folder(&disk, "LarOS Archive", true)?;
    for part in rule.source().split('/') {
        target = folder(&target, part, true)?;
    }
    let mut counts = ArchiveCounts::default();
    let mut remaining = MAX_ENTRIES;
    walk(&source, &target, cutoff, MAX_DEPTH, &mut remaining, &mut counts)?;
    Ok(counts)
}

fn walk(
    source: &File,
    target: &File,
    cutoff: SystemTime,
    depth: usize,
    remaining: &mut usize,
    counts: &mut ArchiveCounts,
) -> io::Result<()> {
    for entry in fs::read_dir(pinned(source))? {
        *remaining = remaining.checked_sub(1).ok_or(io::ErrorKind::InvalidData)?;
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        if !ArchiveRule::allowed_name(&name) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            let next = depth.checked_sub(1).ok_or(io::ErrorKind::InvalidData)?;
            let src = folder(source, &name, false)?;
            let dst = folder(target, &name, true)?;
            walk(&src, &dst, cutoff, next, remaining, counts)?;
        } else if kind.is_file() && !unfinished(&name) {
            super::copy::one(source, target, &name, cutoff, counts)?;
        }
    }
    Ok(())
}

fn unfinished(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        ".part",
        ".partial",
        ".tmp",
        ".crdownload",
        ".download",
        ".aria2",
        ".lock",
        ".db",
        ".sqlite",
        ".sqlite3",
    ]
    .iter()
    .any(|suffix| lower.ends_with(suffix))
}
