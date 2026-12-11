//! Use case: tells the UI whether an installed app's page can open inside a window.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppFraming, AppId, AppPageProbe, AppRepository};

/// Asks the app's page for its framing headers and reads them.
#[derive(Clone)]
pub struct CheckAppFraming {
    repo: Arc<dyn AppRepository>,
    probe: Arc<dyn AppPageProbe>,
}

impl std::fmt::Debug for CheckAppFraming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckAppFraming").finish_non_exhaustive()
    }
}

impl CheckAppFraming {
    pub fn new(repo: Arc<dyn AppRepository>, probe: Arc<dyn AppPageProbe>) -> Self {
        Self { repo, probe }
    }

    /// `NotFound` for an unknown app; a page that does not answer is `Unreachable`, not an error.
    pub async fn execute(&self, id: &AppId) -> Result<AppFraming, DomainError> {
        let app = super::require(self.repo.as_ref(), id).await?;
        let Some(port) = app.web_port else {
            return Ok(AppFraming::NoPage);
        };
        Ok(
            match self.probe.headers(app.web_scheme, port, &app.web_path).await {
                Ok(headers) => AppFraming::from_headers(&headers),
                Err(_) => AppFraming::Unreachable,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use lar_domain::apps::{PageHeaders, WebScheme};

    use super::super::fakes::{Repo, app};
    use super::*;

    struct Probe(Option<&'static str>);

    #[async_trait]
    impl AppPageProbe for Probe {
        async fn headers(&self, _: WebScheme, port: u16, path: &str) -> Result<PageHeaders, DomainError> {
            assert_eq!((port, path), (8080, "/"));
            match self.0 {
                Some(value) => Ok(PageHeaders {
                    frame_options: Some(value.into()),
                    content_security_policy: None,
                }),
                None => Err(DomainError::Unavailable("down")),
            }
        }
    }

    async fn check(probe: Probe, id: &str) -> Result<AppFraming, DomainError> {
        let mut without_page = app("bare");
        without_page.web_port = None;
        let repo = Arc::new(Repo(vec![app("blog"), without_page]));
        CheckAppFraming::new(repo, Arc::new(probe))
            .execute(&AppId::parse(id).unwrap())
            .await
    }

    #[tokio::test]
    async fn reads_the_page_headers() {
        assert_eq!(
            check(Probe(Some("DENY")), "blog").await.unwrap(),
            AppFraming::Blocked
        );
        assert_eq!(check(Probe(Some("")), "blog").await.unwrap(), AppFraming::Allowed);
    }

    #[tokio::test]
    async fn no_page_unreachable_and_unknown() {
        assert_eq!(check(Probe(None), "blog").await.unwrap(), AppFraming::Unreachable);
        assert_eq!(check(Probe(None), "bare").await.unwrap(), AppFraming::NoPage);
        assert!(matches!(
            check(Probe(None), "nope").await,
            Err(DomainError::NotFound(_))
        ));
    }
}
