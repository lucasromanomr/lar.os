//! Refuses to apply a migration without a finished backup of the old system,
//! as written by `scripts/backup-homeio.sh`.

use std::path::Path;

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};

const HEADER: &str = "lar-backup homeio 1";
/// Files a usable Home io backup cannot lack; their checksums are verified.
const REQUIRED: [&str; 2] = ["./database.dump", "./config.tar.gz"];

/// Ok when `dir` holds a complete backup whose database and settings match their checksums.
pub fn verify(dir: &Path) -> anyhow::Result<()> {
    let manifest = std::fs::read_to_string(dir.join("MANIFEST")).with_context(|| {
        format!(
            "{} has no MANIFEST: the backup is missing or did not finish",
            dir.display()
        )
    })?;
    if manifest.lines().next() != Some(HEADER) {
        bail!(
            "{} is not a Home io backup made by scripts/backup-homeio.sh",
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
        let bytes = std::fs::read(dir.join(name)).with_context(|| format!("read {name} from the backup"))?;
        let actual: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual != expected {
            bail!("{name} in the backup is damaged (checksum differs)");
        }
    }
    Ok(())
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
        let manifest = format!(
            "{manifest_header}\ncreated 2026-12-10T00:00:00Z\n{}  ./config.tar.gz\n{}  ./database.dump\n",
            sum(b"config"),
            sum(b"dump")
        );
        std::fs::write(dir.path().join("MANIFEST"), manifest).unwrap();
        dir
    }

    #[test]
    fn accepts_a_complete_backup() {
        verify(backup(HEADER).path()).unwrap();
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
