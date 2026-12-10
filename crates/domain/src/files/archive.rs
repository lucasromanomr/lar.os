//! Archives: which ones can be opened, what they are called, and the port that packs and unpacks them.

use async_trait::async_trait;

use super::{Entry, RelativePath};
use crate::DomainError;

/// The archive formats Files can extract. New archives are always `.zip`, which every
/// computer and phone opens without extra apps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    Zip,
    Tar,
    TarGz,
}

impl ArchiveKind {
    /// The format named by the file's extension (case does not matter), with the name
    /// left once the extension is gone: `("Photos", Zip)` for "Photos.ZIP".
    pub fn from_name(name: &str) -> Option<(&str, Self)> {
        let lower = name.to_ascii_lowercase();
        [
            (".tar.gz", Self::TarGz),
            (".tgz", Self::TarGz),
            (".tar", Self::Tar),
            (".zip", Self::Zip),
        ]
        .into_iter()
        .find(|(ext, _)| lower.len() > ext.len() && lower.ends_with(ext))
        .map(|(ext, kind)| (&name[..name.len() - ext.len()], kind))
    }
}

/// The name of a new archive of `names`: "<name>.zip" for one item, "Archive.zip" for several.
pub fn archive_name(names: &[&str]) -> String {
    match names {
        [one] => format!("{one}.zip"),
        _ => "Archive.zip".to_owned(),
    }
}

/// Port: packs items into a `.zip` and unpacks archives, inside the files root.
#[async_trait]
pub trait Archiver: Send + Sync {
    /// Packs `items` (siblings in one folder) into a new zip at `to`, which must not exist.
    /// Folders go in whole; links go in as links. A failure leaves no half archive.
    async fn compress(&self, items: &[RelativePath], to: &RelativePath) -> Result<Entry, DomainError>;

    /// Unpacks `archive` into the new folder `to`. Entries that would land outside `to`
    /// and links are skipped; an archive larger than the free space is refused.
    /// A failure leaves no half folder.
    async fn extract(
        &self,
        archive: &RelativePath,
        kind: ArchiveKind,
        to: &RelativePath,
    ) -> Result<Entry, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_formats_by_extension() {
        assert_eq!(
            ArchiveKind::from_name("Photos.ZIP"),
            Some(("Photos", ArchiveKind::Zip))
        );
        assert_eq!(
            ArchiveKind::from_name("a.b.tar.gz"),
            Some(("a.b", ArchiveKind::TarGz))
        );
        assert_eq!(ArchiveKind::from_name("x.tgz"), Some(("x", ArchiveKind::TarGz)));
        assert_eq!(ArchiveKind::from_name("x.tar"), Some(("x", ArchiveKind::Tar)));
        assert_eq!(ArchiveKind::from_name(".zip"), None);
        assert_eq!(ArchiveKind::from_name("x.rar"), None);
    }

    #[test]
    fn names_new_archives() {
        assert_eq!(archive_name(&["Trip"]), "Trip.zip");
        assert_eq!(archive_name(&["a", "b"]), "Archive.zip");
    }
}
