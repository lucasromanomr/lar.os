use crate::{DomainError, files::RelativePath};
use async_trait::async_trait;

/// An owner-selected folder and the identity of a specific mounted volume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveRule {
    source: RelativePath,
    volume: String,
    uuid: String,
    days: u16,
}

impl ArchiveRule {
    pub fn new(source: &str, volume: &str, uuid: &str, days: u16) -> Result<Self, DomainError> {
        let source = RelativePath::parse(source)?;
        let mut parts = source.as_str().split('/');
        if !matches!(
            parts.next(),
            Some("Media" | "Photos" | "Videos" | "Music" | "Documents" | "Downloads")
        ) || !source.as_str().contains('/')
            || !parts.all(Self::allowed_name)
            || source.as_str().split('/').count() > 16
            || !Self::allowed_name(volume)
            || uuid.is_empty()
            || uuid.len() > 128
            || !uuid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || !(1..=3650).contains(&days)
        {
            return Err(DomainError::Invalid("invalid archive folder, disk or age".into()));
        }
        Ok(Self {
            source,
            volume: volume.to_owned(),
            uuid: uuid.to_owned(),
            days,
        })
    }

    pub fn source(&self) -> &str {
        self.source.as_str()
    }
    pub fn volume(&self) -> &str {
        &self.volume
    }
    pub fn uuid(&self) -> &str {
        &self.uuid
    }
    pub fn days(&self) -> u16 {
        self.days
    }

    /// Exclude private, temporary and reserved folders at every depth.
    pub fn allowed_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= 255
            && !name.starts_with('.')
            && name.trim() == name
            && !name.contains(['/', '\\', ':'])
            && !name.contains(char::is_control)
            && !matches!(
                name.to_ascii_lowercase().as_str(),
                "appdata" | "apps" | "volumes" | "backup" | "backups" | "restic" | "docker" | "users"
            )
    }
}

/// Counts only files with confirmed matching content.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct ArchiveCounts {
    pub copied: u32,
    pub existing: u32,
}

/// A checked, non-destructive transfer between distinct filesystems.
#[async_trait]
pub trait Archiver: Send + Sync {
    async fn archive(&self, rule: &ArchiveRule) -> Result<ArchiveCounts, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_paths_disk_and_age() {
        for source in [
            "Media",
            "../Media/a",
            "Volumes/USB",
            "Media/.private",
            "Media/Backups/a",
            "AppData/music",
            "Music/A/../B",
        ] {
            assert!(ArchiveRule::new(source, "USB", "a1", 7).is_err(), "{source}");
        }
        for (vol, uuid, days) in [
            ("..", "a", 1),
            ("usb/x", "a", 1),
            ("usb", "", 1),
            ("usb", "a:b", 1),
            ("usb", "a", 0),
            ("usb", "a", 3651),
        ] {
            assert!(ArchiveRule::new("Media/Trips", vol, uuid, days).is_err());
        }
        assert!(ArchiveRule::new("Media/Trips/Paris", "My disk", "b3-15", 30).is_ok());
    }
}
