use async_trait::async_trait;

use super::RelativePath;
use crate::DomainError;

/// Bytes read from the start of a file to tell what it is.
pub const IDENTIFY_BYTES: usize = 8 * 1024;

/// What a file holds, told by its content rather than its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    Image,
    Video,
    Audio,
    Archive,
    /// PDF, office documents, e-books.
    Document,
    Font,
    /// Programs, libraries, disk images and other binary formats with a known signature.
    Application,
    /// Readable text (UTF-8 without NUL bytes).
    Text,
    Unknown,
}

impl ContentKind {
    /// Stable name for the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Archive => "archive",
            Self::Document => "document",
            Self::Font => "font",
            Self::Application => "application",
            Self::Text => "text",
            Self::Unknown => "unknown",
        }
    }
}

/// The result of looking at a file's first bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileIdentity {
    pub kind: ContentKind,
    /// Media type, `application/octet-stream` when unknown.
    pub mime: String,
    /// The usual extension for that content (`png`), when there is one.
    pub extension: Option<String>,
}

/// Whether `head` (the start of a file) reads as text: valid UTF-8 without NUL bytes. A
/// character cut by the end of the sample still counts; an empty file is text.
pub fn looks_like_text(head: &[u8]) -> bool {
    if head.contains(&0) {
        return false;
    }
    match std::str::from_utf8(head) {
        Ok(_) => true,
        // `error_len() == None`: the sample ends in the middle of a character.
        Err(e) => e.error_len().is_none(),
    }
}

/// Tells what a file under the files root holds.
#[async_trait]
pub trait FileIdentifier: Send + Sync {
    /// Looks at the first [`IDENTIFY_BYTES`] of the file `path`.
    async fn identify(&self, path: &RelativePath) -> Result<FileIdentity, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_utf8_without_nul() {
        assert!(looks_like_text(b"hello\nworld"));
        assert!(looks_like_text("ol\u{e1}".as_bytes()));
        assert!(looks_like_text(b""));
        // "á" cut in half by the sample's end.
        assert!(looks_like_text(&"a\u{e1}".as_bytes()[..2]));
        assert!(!looks_like_text(b"PK\x03\x04\x00"));
        assert!(!looks_like_text(b"\xff\xfe\xfd bad"));
    }

    #[test]
    fn kinds_have_api_names() {
        assert_eq!(ContentKind::Document.as_str(), "document");
        assert_eq!(ContentKind::Unknown.as_str(), "unknown");
    }
}
