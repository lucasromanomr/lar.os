use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{ByteStream, Entry, FileName, FileStore, RelativePath};

/// Use case: save a file sent by the client into a folder.
#[derive(Clone)]
pub struct UploadFile {
    store: Arc<dyn FileStore>,
}

impl std::fmt::Debug for UploadFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UploadFile").finish_non_exhaustive()
    }
}

impl UploadFile {
    pub fn new(store: Arc<dyn FileStore>) -> Self {
        Self { store }
    }

    pub async fn execute(
        &self,
        dir: &RelativePath,
        name: &FileName,
        overwrite: bool,
        body: ByteStream,
    ) -> Result<Entry, DomainError> {
        self.store.upload(dir, name, overwrite, body).await
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use futures_util::stream;

    use super::super::fake::Fake;
    use super::*;

    #[tokio::test]
    async fn hands_the_body_to_the_store() {
        let fake = Arc::new(Fake::default());
        let body = ByteStream::new(stream::iter([Ok(Bytes::from("ab")), Ok(Bytes::from("cde"))]));
        let dir = RelativePath::parse("docs").unwrap();
        let name = FileName::parse("a.txt").unwrap();
        let entry = UploadFile::new(fake.clone())
            .execute(&dir, &name, false, body)
            .await
            .unwrap();
        assert_eq!(entry.path.as_str(), "docs/a.txt");
        assert_eq!(fake.calls(), ["upload docs/a.txt 5"]);
    }
}
