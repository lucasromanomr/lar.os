//! Tells what a file holds from its first bytes (magic numbers via the `infer` crate), with a
//! UTF-8 check for plain text, so files with a wrong or missing extension can still be opened.

use std::path::Path;

use async_trait::async_trait;
use infer::MatcherType;
use lar_domain::DomainError;
use lar_domain::files::{
    ContentKind, FileIdentifier, FileIdentity, IDENTIFY_BYTES, RelativePath, looks_like_text,
};
use tokio::io::AsyncReadExt;

use super::jail::{Jail, io_error};

/// Identifies files under the root by content.
#[derive(Debug, Clone)]
pub struct ContentIdentifier {
    jail: Jail,
}

impl ContentIdentifier {
    /// Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
        })
    }
}

/// The identity of a file that starts with `head`.
pub(super) fn identify_head(head: &[u8]) -> FileIdentity {
    if let Some(found) = infer::get(head) {
        return FileIdentity {
            // `infer` files PDFs under archives; for the person a PDF is a document.
            kind: if found.mime_type() == "application/pdf" {
                ContentKind::Document
            } else {
                kind_of(found.matcher_type())
            },
            mime: found.mime_type().to_owned(),
            extension: Some(found.extension().to_owned()),
        };
    }
    if looks_like_text(head) {
        return FileIdentity {
            kind: ContentKind::Text,
            mime: "text/plain".into(),
            extension: Some("txt".into()),
        };
    }
    FileIdentity {
        kind: ContentKind::Unknown,
        mime: "application/octet-stream".into(),
        extension: None,
    }
}

fn kind_of(matcher: MatcherType) -> ContentKind {
    match matcher {
        MatcherType::Image => ContentKind::Image,
        MatcherType::Video => ContentKind::Video,
        MatcherType::Audio => ContentKind::Audio,
        MatcherType::Archive => ContentKind::Archive,
        MatcherType::Book | MatcherType::Doc => ContentKind::Document,
        MatcherType::Font => ContentKind::Font,
        MatcherType::Text => ContentKind::Text,
        MatcherType::App | MatcherType::Custom => ContentKind::Application,
    }
}

#[async_trait]
impl FileIdentifier for ContentIdentifier {
    async fn identify(&self, path: &RelativePath) -> Result<FileIdentity, DomainError> {
        let real = self.jail.real(path).await?;
        // Check the type before opening: opening a FIFO would wait for a writer forever.
        let meta = tokio::fs::metadata(&real)
            .await
            .map_err(|e| io_error(e, path))?;
        if !meta.is_file() {
            return Err(DomainError::Invalid(format!("{path} is not a file")));
        }
        let file = tokio::fs::File::open(&real)
            .await
            .map_err(|e| io_error(e, path))?;
        let mut head = Vec::with_capacity(IDENTIFY_BYTES);
        file.take(IDENTIFY_BYTES as u64)
            .read_to_end(&mut head)
            .await
            .map_err(|e| io_error(e, path))?;
        Ok(identify_head(&head))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_formats_by_signature_not_name() {
        let png = identify_head(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
        assert_eq!(
            (png.kind, png.mime.as_str(), png.extension.as_deref()),
            (ContentKind::Image, "image/png", Some("png"))
        );
        assert_eq!(identify_head(b"%PDF-1.7\n").kind, ContentKind::Document);
        assert_eq!(identify_head(b"PK\x03\x04\x14\0\0\0").kind, ContentKind::Archive);
        let mut elf = b"\x7fELF\x02\x01\x01\0".to_vec();
        elf.resize(64, 0);
        assert_eq!(identify_head(&elf).kind, ContentKind::Application);
    }

    #[test]
    fn falls_back_to_text_or_unknown() {
        assert_eq!(identify_head(b"just some notes\n").kind, ContentKind::Text);
        let blob = identify_head(b"\x01\x02\x00\x03");
        assert_eq!((blob.kind, blob.extension), (ContentKind::Unknown, None));
    }

    #[tokio::test]
    async fn reads_files_inside_the_root_only() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("scan"), b"\xff\xd8\xff\xe0\0\x10JFIF").unwrap();
        std::fs::create_dir(dir.path().join("folder")).unwrap();
        let identifier = ContentIdentifier::open(dir.path()).unwrap();
        let jpeg = identifier
            .identify(&RelativePath::parse("scan").unwrap())
            .await
            .unwrap();
        assert_eq!(jpeg.mime, "image/jpeg");
        let folder = identifier.identify(&RelativePath::parse("folder").unwrap()).await;
        assert!(matches!(folder, Err(DomainError::Invalid(_))));
        let missing = identifier.identify(&RelativePath::parse("nope").unwrap()).await;
        assert!(matches!(missing, Err(DomainError::NotFound(_))));
    }
}
