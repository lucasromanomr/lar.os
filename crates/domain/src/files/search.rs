//! Finding items by name (and kind, size, age) anywhere below a folder.

use std::time::{Duration, SystemTime};

use async_trait::async_trait;

use super::{Entry, EntryKind, RelativePath};
use crate::DomainError;

/// Most results one search returns; the result says when there were more.
pub const MAX_SEARCH_RESULTS: usize = 500;

/// What kind of item a search keeps, told by the name's extension (folders by their type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    Folder,
    Image,
    Video,
    Audio,
    Document,
    Archive,
}

impl SearchKind {
    /// Parses the wire name (`folder`, `image`, ...).
    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw {
            "folder" => Self::Folder,
            "image" => Self::Image,
            "video" => Self::Video,
            "audio" => Self::Audio,
            "document" => Self::Document,
            "archive" => Self::Archive,
            _ => return None,
        })
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Folder => &[],
            Self::Image => &[
                "jpg", "jpeg", "png", "gif", "webp", "avif", "heic", "heif", "bmp", "tif", "tiff", "svg",
                "raw", "dng", "cr2", "nef", "arw",
            ],
            Self::Video => &[
                "mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "flv", "mpg", "mpeg", "ts", "m2ts", "3gp",
            ],
            Self::Audio => &[
                "mp3", "m4a", "aac", "flac", "wav", "ogg", "opus", "wma", "aiff", "alac",
            ],
            Self::Document => &[
                "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx",
                "odp", "pages", "numbers", "key", "epub",
            ],
            Self::Archive => &["zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "zst"],
        }
    }

    fn accepts(self, name: &str, kind: EntryKind) -> bool {
        if self == Self::Folder {
            return kind == EntryKind::Dir;
        }
        if kind == EntryKind::Dir {
            return false;
        }
        let Some((_, ext)) = name.rsplit_once('.') else {
            return false;
        };
        let ext = ext.to_ascii_lowercase();
        self.extensions().contains(&ext.as_str())
    }
}

/// A validated search: below `dir`, names containing `text` (case and accents ignored).
#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub dir: RelativePath,
    text: String,
    pub kind: Option<SearchKind>,
    pub min_bytes: Option<u64>,
    /// Only items changed after this moment.
    pub modified_after: Option<SystemTime>,
}

impl SearchQuery {
    /// `text` needs at least 2 letters after trimming (a single letter matches nearly everything)
    /// and at most 200 characters.
    pub fn new(
        dir: RelativePath,
        text: &str,
        kind: Option<SearchKind>,
        min_bytes: Option<u64>,
        within_days: Option<u32>,
        now: SystemTime,
    ) -> Result<Self, DomainError> {
        let text = fold(text.trim());
        let chars = text.chars().count();
        if !(2..=200).contains(&chars) {
            return Err(DomainError::Invalid("a search needs 2 to 200 characters".into()));
        }
        let modified_after = within_days.map(|days| now - Duration::from_secs(u64::from(days) * 86_400));
        Ok(Self {
            dir,
            text,
            kind,
            min_bytes,
            modified_after,
        })
    }

    /// The folded text being searched for.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the name alone matches; the walk checks this before reading metadata.
    pub fn matches_name(&self, name: &str) -> bool {
        fold(name).contains(&self.text)
    }

    /// Whether an item found by name passes the other filters.
    pub fn accepts(&self, entry: &Entry) -> bool {
        self.kind.is_none_or(|kind| kind.accepts(&entry.name, entry.kind))
            && self
                .min_bytes
                .is_none_or(|min| entry.kind != EntryKind::Dir && entry.size_bytes >= min)
            && self.modified_after.is_none_or(|after| entry.modified >= after)
    }
}

/// Lower case without the accents of Latin letters, so "Relatório" is found by "relatorio".
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// Items found, nearest folders first, and whether the search stopped at a limit.
#[derive(Debug, Default)]
pub struct SearchResult {
    pub entries: Vec<Entry>,
    pub truncated: bool,
}

/// Port: walks the tree below a folder looking for matching items.
#[async_trait]
pub trait FileSearcher: Send + Sync {
    /// Results stay inside the files root; links are listed but never followed.
    async fn search(&self, query: &SearchQuery) -> Result<SearchResult, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, kind: EntryKind, size: u64, age_days: u64) -> Entry {
        Entry {
            name: name.into(),
            path: RelativePath::parse(name).unwrap(),
            kind,
            size_bytes: size,
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs((100 - age_days) * 86_400),
        }
    }

    fn query(
        text: &str,
        kind: Option<SearchKind>,
        min: Option<u64>,
        days: Option<u32>,
    ) -> Result<SearchQuery, DomainError> {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(100 * 86_400);
        SearchQuery::new(RelativePath::parse("").unwrap(), text, kind, min, days, now)
    }

    #[test]
    fn ignores_case_and_accents() {
        let q = query("  Relatorio ", None, None, None).unwrap();
        assert!(q.matches_name("RELATÓRIO final.pdf"));
        assert!(!q.matches_name("notas.txt"));
        assert!(query("a", None, None, None).is_err());
    }

    #[test]
    fn filters_by_kind_size_and_age() {
        let photos = query("ab", Some(SearchKind::Image), None, None).unwrap();
        assert!(photos.accepts(&entry("ab.JPG", EntryKind::File, 1, 0)));
        assert!(!photos.accepts(&entry("ab.mp4", EntryKind::File, 1, 0)));
        assert!(!photos.accepts(&entry("ab.jpg", EntryKind::Dir, 0, 0)));
        let folders = query("ab", Some(SearchKind::Folder), None, None).unwrap();
        assert!(folders.accepts(&entry("ab", EntryKind::Dir, 0, 0)));
        let big = query("ab", None, Some(10), None).unwrap();
        assert!(
            big.accepts(&entry("ab", EntryKind::File, 10, 0))
                && !big.accepts(&entry("ab", EntryKind::File, 9, 0))
        );
        let recent = query("ab", None, None, Some(7)).unwrap();
        assert!(
            recent.accepts(&entry("ab", EntryKind::File, 1, 6))
                && !recent.accepts(&entry("ab", EntryKind::File, 1, 8))
        );
    }

    #[test]
    fn parses_only_the_known_wire_kinds() {
        for (raw, kind) in [
            ("folder", SearchKind::Folder),
            ("image", SearchKind::Image),
            ("video", SearchKind::Video),
            ("audio", SearchKind::Audio),
            ("document", SearchKind::Document),
            ("archive", SearchKind::Archive),
        ] {
            assert_eq!(SearchKind::parse(raw), Some(kind));
        }
        assert_eq!(SearchKind::parse("Image"), None);
        assert_eq!(SearchKind::parse(""), None);
    }

    #[test]
    fn kind_is_told_by_the_last_extension_only() {
        let archives = query("ab", Some(SearchKind::Archive), None, None).unwrap();
        assert!(archives.accepts(&entry("ab.tar.gz", EntryKind::File, 1, 0)));
        assert!(!archives.accepts(&entry("ab.zip.txt", EntryKind::File, 1, 0)));
        assert!(!archives.accepts(&entry("abzip", EntryKind::File, 1, 0)));
        let docs = query("ab", Some(SearchKind::Document), None, None).unwrap();
        assert!(docs.accepts(&entry("ab.PDF", EntryKind::File, 1, 0)));
        let audio = query("ab", Some(SearchKind::Audio), None, None).unwrap();
        assert!(audio.accepts(&entry("ab.flac", EntryKind::File, 1, 0)));
        let video = query("ab", Some(SearchKind::Video), None, None).unwrap();
        assert!(video.accepts(&entry("ab.mkv", EntryKind::File, 1, 0)));
    }

    #[test]
    fn a_size_filter_never_keeps_folders() {
        let big = query("ab", None, Some(0), None).unwrap();
        assert!(!big.accepts(&entry("ab", EntryKind::Dir, 4096, 0)));
    }

    #[test]
    fn text_length_is_counted_in_characters_after_trimming() {
        assert!(query(" é ", None, None, None).is_err());
        assert_eq!(query("ÇÃ", None, None, None).unwrap().text(), "ca");
        assert!(query(&"á".repeat(200), None, None, None).is_ok());
        assert!(query(&"a".repeat(201), None, None, None).is_err());
    }

    #[test]
    fn folds_latin_accents_and_keeps_other_scripts() {
        assert_eq!(
            fold("ÁÀÂÃÄÅ éèêë íìîï óòôõö úùûü ç ñ"),
            "aaaaaa eeee iiii ooooo uuuu c n"
        );
        assert_eq!(fold("Ж日本"), "ж日本");
    }
}
