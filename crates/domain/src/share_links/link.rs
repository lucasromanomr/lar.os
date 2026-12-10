use std::fmt;
use std::time::SystemTime;

use crate::files::{Download, RelativePath};

/// Database id of a share link.
pub type ShareLinkId = i64;

/// An Argon2 hash of a link password. Never printed, never sent to clients.
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordHash(pub String);

impl fmt::Debug for PasswordHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PasswordHash(***)")
    }
}

/// Everything of a link before it is saved (it has no id yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareLinkDraft {
    pub path: RelativePath,
    pub is_folder: bool,
    pub created_at: SystemTime,
    pub expires_at: Option<SystemTime>,
    pub password: Option<PasswordHash>,
    pub max_downloads: Option<u32>,
}

/// A saved share link. The token itself is not here: only its hash is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareLink {
    pub id: ShareLinkId,
    /// Relative to the files root; never the root itself.
    pub path: RelativePath,
    /// What the target was when the link was made.
    pub is_folder: bool,
    pub created_at: SystemTime,
    pub expires_at: Option<SystemTime>,
    pub password: Option<PasswordHash>,
    pub max_downloads: Option<u32>,
    pub downloads: u32,
}

impl ShareLink {
    /// Not past its expiry. A live link can still serve a resumed download.
    pub fn is_live(&self, now: SystemTime) -> bool {
        self.expires_at.is_none_or(|at| now < at)
    }

    /// Live and with downloads left: the link opens for new visitors.
    pub fn is_active(&self, now: SystemTime) -> bool {
        self.is_live(now) && self.max_downloads.is_none_or(|max| self.downloads < max)
    }

    /// Whether a password must be given before the target is shown.
    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }
}

/// A download counts against the limit when it sends the file's first byte;
/// a request that resumes or seeks (a range starting later) does not. Decided
/// on the resolved range, so `bytes=-<huge>` covering the whole file counts.
pub fn counts_as_download(download: &Download) -> bool {
    match download {
        Download::Full { .. } => true,
        Download::Partial { first, .. } => *first == 0,
        Download::RangeNotSatisfiable { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn link(expires_in: Option<u64>, max: Option<u32>, downloads: u32) -> ShareLink {
        let created_at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
        ShareLink {
            id: 1,
            path: RelativePath::parse("a").unwrap(),
            is_folder: false,
            created_at,
            expires_at: expires_in.map(|s| created_at + Duration::from_secs(s)),
            password: None,
            max_downloads: max,
            downloads,
        }
    }

    #[test]
    fn expiry_ends_the_link() {
        let l = link(Some(60), None, 0);
        assert!(l.is_active(l.created_at + Duration::from_secs(59)));
        assert!(!l.is_live(l.created_at + Duration::from_secs(60)));
        assert!(!l.is_active(l.created_at + Duration::from_secs(61)));
        assert!(link(None, None, 0).is_active(SystemTime::now()));
    }

    #[test]
    fn used_up_links_stay_live_but_inactive() {
        let l = link(None, Some(2), 2);
        assert!(l.is_live(l.created_at));
        assert!(!l.is_active(l.created_at));
        assert!(link(None, Some(2), 1).is_active(l.created_at));
    }

    /// A body that never yields: only the shape of the download matters here.
    struct NoBytes;

    impl futures_core::Stream for NoBytes {
        type Item = std::io::Result<bytes::Bytes>;
        fn poll_next(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Self::Item>> {
            std::task::Poll::Ready(None)
        }
    }

    fn partial(first: u64) -> Download {
        Download::Partial {
            entry: crate::files::Entry {
                name: "a".into(),
                path: RelativePath::parse("a").unwrap(),
                kind: crate::files::EntryKind::File,
                size_bytes: 10,
                modified: SystemTime::UNIX_EPOCH,
            },
            first,
            last: 9,
            body: crate::files::ByteStream::new(NoBytes),
        }
    }

    #[test]
    fn only_downloads_that_send_the_first_byte_count() {
        assert!(counts_as_download(&partial(0)));
        assert!(!counts_as_download(&partial(1)));
        assert!(!counts_as_download(&Download::RangeNotSatisfiable { size: 10 }));
    }

    #[test]
    fn debug_hides_the_hash() {
        let mut l = link(None, None, 0);
        l.password = Some(PasswordHash("$argon2id$secret".into()));
        assert!(!format!("{l:?}").contains("argon2id"));
        assert!(l.has_password());
    }
}
