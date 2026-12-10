use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{ByteRange, Download, RelativePath};
use lar_domain::share_links::{ShareContent, ShareToken, counts_as_download};

use super::ShareAccess;
use super::access::{hide_missing, not_found};

/// Use case (public): stream the shared file, or a file inside a shared folder.
#[derive(Clone)]
pub struct DownloadShared {
    access: ShareAccess,
    content: Arc<dyn ShareContent>,
}

impl std::fmt::Debug for DownloadShared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadShared").finish_non_exhaustive()
    }
}

impl DownloadShared {
    /// Wires the use case to its ports.
    pub fn new(access: ShareAccess, content: Arc<dyn ShareContent>) -> Self {
        Self { access, content }
    }

    /// `inner` is the root for a file link and a file path for a folder link.
    ///
    /// A download that sends the first byte counts against the limit; resumed
    /// ranges only need the link to be live. The file is opened first and
    /// counted after, so a missing file never uses up a download, and the
    /// count is one atomic step in the store, so parallel downloads never pass
    /// the limit. Whether it counts is decided on the resolved range, so a
    /// suffix range that covers the whole file counts too.
    pub async fn execute(
        &self,
        token: &str,
        grant: Option<&ShareToken>,
        inner: &RelativePath,
        range: Option<ByteRange>,
    ) -> Result<Download, DomainError> {
        let now = self.access.now();
        let link = self.access.find(token).await?;
        if !link.is_live(now) {
            return Err(not_found());
        }
        self.access.ensure_unlocked(&link, grant, now).await?;
        match (link.is_folder, inner.is_root()) {
            (false, false) => return Err(DomainError::Invalid("this link shares a single file".into())),
            (true, true) => {
                return Err(DomainError::Invalid(
                    "name a file inside the shared folder".into(),
                ));
            }
            _ => {}
        }
        let download = self
            .content
            .download(&link.path, inner, range)
            .await
            .map_err(hide_missing)?;
        if counts_as_download(&download)
            && (!link.is_active(now) || !self.access.repo().count_download(link.id, now).await?)
        {
            return Err(not_found());
        }
        Ok(download)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lar_domain::share_links::ShareLinkRepository;

    use crate::share_links::fakes::Fakes;

    fn root() -> RelativePath {
        RelativePath::root()
    }

    #[tokio::test]
    async fn limit_counts_full_downloads_only() {
        let f = Fakes::default();
        let token = f.link("a.txt", None, None).await;
        let id = f.repo.find_by_token(&token).await.unwrap().unwrap().id;
        f.repo.set_max(id, 2);
        let t = token.to_text();
        let dl = f.download();
        dl.execute(&t, None, &root(), None).await.unwrap();
        // A resumed range does not count.
        let resume = Some(ByteRange::From { start: 3, end: None });
        dl.execute(&t, None, &root(), resume).await.unwrap();
        dl.execute(&t, None, &root(), None).await.unwrap();
        let err = dl.execute(&t, None, &root(), None).await.unwrap_err();
        assert_eq!(err.to_string(), "share link not found");
        // Resuming the last download still works while the link is live.
        assert!(dl.execute(&t, None, &root(), resume).await.is_ok());
        assert_eq!(f.repo.find_by_token(&token).await.unwrap().unwrap().downloads, 2);
    }

    #[tokio::test]
    async fn a_suffix_range_over_the_whole_file_counts() {
        let f = Fakes::default();
        let token = f.link("a.txt", None, None).await;
        let id = f.repo.find_by_token(&token).await.unwrap().unwrap().id;
        f.repo.set_max(id, 1);
        let t = token.to_text();
        let whole = Some(ByteRange::Last(u64::MAX));
        f.download().execute(&t, None, &root(), whole).await.unwrap();
        let err = f.download().execute(&t, None, &root(), whole).await.unwrap_err();
        assert_eq!(err.to_string(), "share link not found");
    }

    #[tokio::test]
    async fn a_moved_file_never_reveals_its_path() {
        let f = Fakes::default();
        let token = f.link("Photos", None, None).await.to_text();
        let missing = RelativePath::parse("missing.jpg").unwrap();
        let err = f
            .download()
            .execute(&token, None, &missing, None)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "share link not found");
    }

    #[tokio::test]
    async fn missing_files_do_not_use_up_a_download() {
        let f = Fakes::default();
        let token = f.link("Photos", None, None).await;
        let missing = RelativePath::parse("missing.jpg").unwrap();
        assert!(
            f.download()
                .execute(&token.to_text(), None, &missing, None)
                .await
                .is_err()
        );
        assert_eq!(f.repo.find_by_token(&token).await.unwrap().unwrap().downloads, 0);
        let file = RelativePath::parse("b.jpg").unwrap();
        f.download()
            .execute(&token.to_text(), None, &file, None)
            .await
            .unwrap();
        assert_eq!(f.repo.find_by_token(&token).await.unwrap().unwrap().downloads, 1);
    }

    #[tokio::test]
    async fn shape_and_password_rules() {
        let f = Fakes::default();
        let file = f.link("a.txt", None, None).await.to_text();
        let folder = f.link("Photos", None, None).await.to_text();
        let inner = RelativePath::parse("b.jpg").unwrap();
        let dl = f.download();
        assert!(matches!(
            dl.execute(&file, None, &inner, None).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            dl.execute(&folder, None, &root(), None).await,
            Err(DomainError::Invalid(_))
        ));
        let locked = f.link("a.txt", Some("long enough"), None).await.to_text();
        assert!(matches!(
            dl.execute(&locked, None, &root(), None).await,
            Err(DomainError::Unauthorized)
        ));
    }
}
