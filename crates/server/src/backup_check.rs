//! Refuses to apply a migration without a finished backup of the old system,
//! as written by `scripts/backup-legacy.sh`.

use std::io::Read;
use std::path::Path;

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};

const HEADER: &str = "lar-backup legacy 1";
const PREVIOUS_HEADER: &str = "lar-backup homeio 1";
/// Required files in a migration backup; their checksums are verified.
/// `volumes.txt` is only written once Docker answered, so app volumes were copied.
const REQUIRED: [&str; 3] = ["./database.dump", "./config.tar.gz", "./system/volumes.txt"];

/// Ok when `dir` holds a complete backup whose database and settings match their checksums.
pub fn verify(dir: &Path) -> anyhow::Result<()> {
    let manifest = std::fs::read_to_string(dir.join("MANIFEST")).with_context(|| {
        format!(
            "{} has no MANIFEST: the backup is missing or did not finish",
            dir.display()
        )
    })?;
    if !matches!(manifest.lines().next(), Some(HEADER | PREVIOUS_HEADER)) {
        bail!(
            "{} is not a migration backup made by backup-legacy.sh",
            dir.display()
        );
    }
    for name in REQUIRED {
        // sha256sum lines: "<hex>  <path>".
        let Some(expected) = manifest
            .lines()
            .filter_map(|line| line.split_once("  "))
            .find_map(|(sum, path)| (path == name).then_some(sum))
        else {
            bail!("the backup manifest does not list {name}");
        };
        let actual = sha256_file(&dir.join(name)).with_context(|| format!("read {name} from the backup"))?;
        if actual != expected {
            bail!("{name} in the backup is damaged (checksum differs)");
        }
    }
    Ok(())
}

/// Hex SHA-256 of a file, read in fixed-size chunks: dumps can be larger than the Pi's memory.
fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn sum(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn backup(manifest_header: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("database.dump"), b"dump").unwrap();
        std::fs::write(dir.path().join("config.tar.gz"), b"config").unwrap();
        std::fs::create_dir(dir.path().join("system")).unwrap();
        std::fs::write(dir.path().join("system/volumes.txt"), b"vol\n").unwrap();
        let manifest = format!(
            "{manifest_header}\ncreated 2026-12-10T00:00:00Z\n{}  ./config.tar.gz\n{}  ./database.dump\n{}  ./system/volumes.txt\n",
            sum(b"config"),
            sum(b"dump"),
            sum(b"vol\n")
        );
        std::fs::write(dir.path().join("MANIFEST"), manifest).unwrap();
        dir
    }

    #[test]
    fn accepts_a_complete_backup() {
        verify(backup(HEADER).path()).unwrap();
        verify(backup(PREVIOUS_HEADER).path()).unwrap();
    }

    #[test]
    fn refuses_missing_foreign_or_damaged_backups() {
        assert!(verify(tempfile::tempdir().unwrap().path()).is_err());
        assert!(verify(backup("something else").path()).is_err());
        let damaged = backup(HEADER);
        std::fs::write(damaged.path().join("database.dump"), b"changed").unwrap();
        assert!(verify(damaged.path()).is_err());
    }
}
