//! Saving a text file from the editor, refusing to overwrite changes made elsewhere since the
//! editor opened it.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use lar_domain::DomainError;
use lar_domain::files::{ByteStream, Download, Entry, FileName, FileStore, RelativePath};

/// Largest text the editor saves (5 MiB); bigger files are not edited in the browser.
pub const MAX_TEXT_BYTES: usize = 5 * 1024 * 1024;

/// How a save treats what is on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMode {
    /// A new file: refuse when one exists.
    Create,
    /// Only over the version the editor loaded, with this modification time (whole seconds,
    /// as listings show it).
    IfUnchanged(SystemTime),
    /// Replace whatever is there (the person chose to keep their version).
    Overwrite,
}

/// Use case: write the editor's text to a file.
#[derive(Clone)]
pub struct SaveText {
    store: Arc<dyn FileStore>,
}

impl std::fmt::Debug for SaveText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SaveText").finish_non_exhaustive()
    }
}

impl SaveText {
    pub fn new(store: Arc<dyn FileStore>) -> Self {
        Self { store }
    }

    /// Saves `text` to `path` as `mode` says; with `IfUnchanged`, nothing is written when the
    /// file changed or vanished since the editor loaded it.
    pub async fn execute(
        &self,
        path: &RelativePath,
        mode: SaveMode,
        text: Bytes,
    ) -> Result<Entry, DomainError> {
        if text.len() > MAX_TEXT_BYTES {
            return Err(DomainError::invalid(
                "text_too_large",
                "the text is larger than 5 MiB",
            ));
        }
        if std::str::from_utf8(&text).is_err() {
            return Err(DomainError::invalid(
                "not_utf8_text",
                "the text is not valid UTF-8",
            ));
        }
        let (Some(dir), Some(name)) = (path.parent(), path.name()) else {
            return Err(DomainError::Invalid("the root is not a file".into()));
        };
        let name = FileName::parse(name)?;
        if let SaveMode::IfUnchanged(expected) = mode {
            // shortcut: a write landing between this check and the save below is not caught; the
            // window is milliseconds and the editor is one person's tool.
            let current = self.modified(path).await?;
            if current.map(seconds) != Some(seconds(expected)) {
                return Err(DomainError::conflict(
                    "changed_elsewhere",
                    "the file changed since it was opened",
                ));
            }
        }
        let body = ByteStream::new(futures_util::stream::iter([Ok(text)]));
        self.store
            .upload(&dir, &name, mode != SaveMode::Create, body)
            .await
    }

    /// The file's modification time, `None` when it no longer exists.
    async fn modified(&self, path: &RelativePath) -> Result<Option<SystemTime>, DomainError> {
        match self.store.download(path, None).await {
            Ok(Download::Full { entry, .. } | Download::Partial { entry, .. }) => Ok(Some(entry.modified)),
            Ok(Download::RangeNotSatisfiable { .. }) => Err(DomainError::Invalid("not a file".into())),
            Err(DomainError::NotFound(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

fn seconds(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
#[path = "save_text_tests.rs"]
mod tests;
