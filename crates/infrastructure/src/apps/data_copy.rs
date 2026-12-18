//! A bounded depth-first walk of a stopped app. Both trees are pinned by
//! descriptor. No recursive operation ever follows a path from the network.

use std::ffi::CStr;
use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;

use rustix::fs::{self, Dir, Gid, Mode, OFlags, Uid};
use sha2::{Digest, Sha256};

const PRIVATE: Mode = Mode::from_raw_mode(0o700);
const DIRECTORY: OFlags = OFlags::DIRECTORY.union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC);
const READ: OFlags = OFlags::NOFOLLOW.union(OFlags::CLOEXEC).union(OFlags::NONBLOCK);
const MAX_DEPTH: usize = 64;

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unsupported or changed app data")
}

pub(super) fn child(parent: &File, name: &str) -> io::Result<File> {
    Ok(fs::openat(parent, name, DIRECTORY, Mode::empty())?.into())
}

pub(super) fn measure(source: &File) -> io::Result<u64> {
    walk(source, Pass::Measure, 0)
}

/// A fresh destination, private even if the data folder itself was public.
pub(super) fn copy(source: &File, volume: &File, name: &str) -> io::Result<()> {
    fs::mkdirat(volume, name, PRIVATE)?;
    let folder = child(volume, name)?;
    fs::mkdirat(&folder, "data", PRIVATE)?;
    let data = child(&folder, "data")?;
    walk(source, Pass::Copy(&data), 0)?;
    folder.sync_all()?;
    volume.sync_all()?;
    walk(source, Pass::Verify(&data), 0)?;
    Ok(())
}

#[derive(Clone, Copy)]
enum Pass<'a> {
    Measure,
    Copy(&'a File),
    Verify(&'a File),
}

fn check(file: &File, device: u64) -> io::Result<Metadata> {
    let m = file.metadata()?;
    if m.dev() != device
        || !(m.is_dir() || (m.is_file() && m.nlink() == 1))
        || m.mode() & 0o6000 != 0
        || fs::flistxattr_query(file)? != 0
    {
        return Err(invalid());
    }
    Ok(m)
}

fn preserve(meta: &Metadata, dest: &File) -> io::Result<()> {
    fs::fchown(
        dest,
        Some(Uid::from_raw(meta.uid())),
        Some(Gid::from_raw(meta.gid())),
    )?;
    dest.set_permissions(meta.permissions())?;
    dest.set_modified(meta.modified()?)?;
    dest.sync_all()
}

fn verify(meta: &Metadata, dest: &File) -> io::Result<()> {
    let other = dest.metadata()?;
    if (meta.uid(), meta.gid(), meta.mode(), meta.modified()?)
        != (other.uid(), other.gid(), other.mode(), other.modified()?)
    {
        return Err(invalid());
    }
    Ok(())
}

fn walk(source: &File, pass: Pass<'_>, depth: usize) -> io::Result<u64> {
    if depth > MAX_DEPTH {
        return Err(invalid());
    }
    let device = source.metadata()?.dev();
    let own = check(source, device)?;
    let mut bytes: u64 = 4096;
    let mut count = 2;
    for entry in Dir::read_from(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        count += 1;
        let kind = entry.file_type();
        if !matches!(kind, fs::FileType::Directory | fs::FileType::RegularFile) {
            return Err(invalid());
        }
        let file = File::from(fs::openat(source, name, READ, Mode::empty())?);
        let meta = check(&file, device)?;
        let size = if matches!(pass, Pass::Measure) {
            if meta.is_dir() {
                walk(&file, pass, depth + 1)?
            } else {
                meta.len()
            }
        } else {
            visit(&file, &meta, name, pass, depth)?
        };
        bytes = bytes.saturating_add(size).saturating_add(4096);
    }
    match pass {
        Pass::Measure => {}
        Pass::Copy(dest) => preserve(&own, dest)?,
        Pass::Verify(dest) => {
            verify(&own, dest)?;
            if Dir::read_from(dest)?.count() != count {
                return Err(invalid());
            }
        }
    }
    Ok(bytes)
}

fn visit(mut source: &File, meta: &Metadata, name: &CStr, pass: Pass<'_>, depth: usize) -> io::Result<u64> {
    match pass {
        Pass::Copy(parent) if meta.is_dir() => {
            fs::mkdirat(parent, name, PRIVATE)?;
            let dir = File::from(fs::openat(parent, name, DIRECTORY, Mode::empty())?);
            walk(source, Pass::Copy(&dir), depth + 1)
        }
        Pass::Copy(parent) => {
            let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW;
            let mut dest = File::from(fs::openat(parent, name, flags, Mode::from_raw_mode(0o600))?);
            if io::copy(&mut source, &mut dest)? != meta.len() {
                return Err(invalid());
            }
            preserve(meta, &dest)?;
            Ok(meta.len())
        }
        Pass::Verify(parent) => {
            let dest = File::from(fs::openat(parent, name, READ, Mode::empty())?);
            check(&dest, parent.metadata()?.dev())?;
            verify(meta, &dest)?;
            if meta.is_dir() {
                return walk(source, Pass::Verify(&dest), depth + 1);
            }
            if digest(source)? != digest(&dest)? {
                return Err(invalid());
            }
            Ok(meta.len())
        }
        Pass::Measure => Err(invalid()),
    }
}

fn digest(mut file: &File) -> io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(hash.finalize().into());
        }
        hash.update(&buffer[..read]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn fresh_copy_preserves_ownership_modes_and_content_and_detects_changes() {
        let disk = tempfile::tempdir().unwrap();
        let root = disk.path();
        fs::create_dir_all(root.join("source/db")).unwrap();
        fs::write(root.join("source/db/records"), b"data").unwrap();
        let volume = File::open(root).unwrap();
        let source = child(&volume, "source").unwrap();
        assert!(measure(&source).unwrap() >= 4);
        copy(&source, &volume, "new").unwrap();
        assert_eq!(fs::read(root.join("new/data/db/records")).unwrap(), b"data");
        assert!(copy(&source, &volume, "new").is_err());
        fs::write(root.join("new/data/db/records"), b"oops").unwrap();
        let data = File::open(root.join("new/data")).unwrap();
        assert!(walk(&source, Pass::Verify(&data), 0).is_err());
        assert_eq!(fs::read(root.join("source/db/records")).unwrap(), b"data");
    }

    #[test]
    fn refuses_links_and_never_writes_to_a_preexisting_destination() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("source")).unwrap();
        fs::write(root.join("outside"), b"private").unwrap();
        symlink("../outside", root.join("source/link")).unwrap();
        let volume = File::open(root).unwrap();
        let source = child(&volume, "source").unwrap();
        assert!(measure(&source).is_err());
        fs::remove_file(root.join("source/link")).unwrap();
        fs::hard_link(root.join("outside"), root.join("source/link")).unwrap();
        assert!(measure(&source).is_err());
        symlink(root, root.join("target")).unwrap();
        assert!(copy(&source, &volume, "target").is_err());
        assert!(!root.join("data").exists());
    }
}
