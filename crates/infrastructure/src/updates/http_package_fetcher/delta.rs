//! Optional differential transport. Successful downloads reproduce the published
//! archive byte for byte. No tool sees a path supplied by a release asset.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use lar_domain::updates::{DeltaRef, Progress, parse_checksum};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use super::{HttpPackageFetcher, MAX_CHECKSUM_BYTES, read_limited};

const LIMIT: u64 = 128 * 1024 * 1024;
const ZSTD: &str = "/usr/bin/zstd";
const GZIP: &str = "/usr/bin/gzip";

impl HttpPackageFetcher {
    pub(super) async fn try_delta(
        &self,
        patch: &DeltaRef,
        expected: &str,
        progress: &mut dyn Progress,
    ) -> Result<TempDir, ()> {
        if !Path::new(ZSTD).is_file() || !Path::new(GZIP).is_file() {
            return Err(());
        }
        let response = self.get(&patch.checksum_url).await.map_err(|_| ())?;
        let bytes = read_limited(response, MAX_CHECKSUM_BYTES).await.map_err(|_| ())?;
        let text = std::str::from_utf8(&bytes).map_err(|_| ())?;
        let digest = parse_checksum(text, &patch.file_name).map_err(|_| ())?;
        let required = parse_checksum(text.lines().nth(1).ok_or(())?, "base").map_err(|_| ())?;

        let temp = tempfile::tempdir_in(&self.dir).map_err(|_| ())?;
        let prefix = self.prefix.clone();
        let base = temp.path().join("base");
        let actual = tokio::task::spawn_blocking(move || reference(&prefix, &base))
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        if required != actual {
            return Err(());
        }

        let mut limited = self.clone();
        limited.max_bytes = self.max_bytes.min(LIMIT);
        let response = self.get(&patch.url).await.map_err(|_| ())?;
        let actual = limited
            .save(response, &temp.path().join("patch"), progress)
            .await
            .map_err(|_| ())?;
        if digest != actual {
            return Err(());
        }
        let rebuild = async {
            run(
                temp.path(),
                ZSTD,
                &["-q", "-d", "-c", "-M256MB", "--patch-from=base", "patch"],
                "release.tar",
                LIMIT,
            )
            .await?;
            run(
                temp.path(),
                GZIP,
                &["-n", "-6", "-c", "release.tar"],
                "release.gz",
                limited.max_bytes,
            )
            .await
        };
        tokio::time::timeout(Duration::from_secs(300), rebuild)
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        let output = temp.path().join("release.gz");
        let actual = tokio::task::spawn_blocking(move || hash(&output))
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        if actual != expected {
            return Err(());
        }
        Ok(temp)
    }
}

fn hash(path: &Path) -> io::Result<String> {
    let mut digest = Sha256::new();
    let mut file = File::open(path)?;
    let mut buf = [0; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
    }
    Ok(digest.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>, depth: u8) -> io::Result<()> {
    if depth > 24 || !dir.symlink_metadata()?.is_dir() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            collect(&entry.path(), files, depth + 1)?;
        } else if entry.file_type()?.is_file() && files.len() < 8192 {
            files.push(entry.path());
        } else {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(())
}

fn reference(prefix: &Path, dest: &Path) -> io::Result<String> {
    let live = prefix.join("web");
    let bundled = prefix.join("web.bundled");
    // An earlier full upgrade can leave the previous version's fallback behind.
    let revised = fs::read_to_string(live.join("lar-web-version.txt"))
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u32>().ok())
        .is_some_and(|n| n != 0);
    let web = if revised { bundled } else { live };
    let mut files = vec![prefix.join("bin/lar")];
    collect(&web, &mut files, 0)?;
    // Sort complete relative paths, just as the release builder does.
    files[1..].sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    let mut out = File::create(dest)?;
    let mut left = LIMIT;
    for file in files {
        if !file.symlink_metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let written = io::copy(&mut File::open(file)?.take(left + 1), &mut out)?;
        left = left.checked_sub(written).ok_or(io::ErrorKind::InvalidData)?;
    }
    drop(out);
    hash(dest)
}

async fn run(dir: &Path, program: &str, args: &[&str], dest: &str, max: u64) -> io::Result<()> {
    let mut child = Command::new(program)
        .current_dir(dir)
        .env_clear()
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or(io::ErrorKind::BrokenPipe)?
        .take(max + 1);
    let mut out = tokio::fs::File::create(dir.join(dest)).await?;
    if tokio::io::copy(&mut stdout, &mut out).await? > max || !child.wait().await?.success() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    out.sync_all().await
}
