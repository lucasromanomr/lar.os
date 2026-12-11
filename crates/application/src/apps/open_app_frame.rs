//! Use case: the frame listener port that shows an installed app's page in a LarOS window.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository, FrameListeners, FrameScheme, WebScheme};

/// Opens (or finds) the frame listener of an app.
#[derive(Clone)]
pub struct OpenAppFrame {
    repo: Arc<dyn AppRepository>,
    frames: Arc<dyn FrameListeners>,
}

impl std::fmt::Debug for OpenAppFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAppFrame").finish_non_exhaustive()
    }
}

impl OpenAppFrame {
    pub fn new(repo: Arc<dyn AppRepository>, frames: Arc<dyn FrameListeners>) -> Self {
        Self { repo, frames }
    }

    /// The listener's port, or `None` when the app has no page or serves HTTPS itself
    /// (the proxy speaks HTTP to apps); the UI then opens the app's own address.
    pub async fn execute(&self, id: &AppId, scheme: FrameScheme) -> Result<Option<u16>, DomainError> {
        let app = super::require(self.repo.as_ref(), id).await?;
        match (app.web_port, app.web_scheme) {
            (Some(port), WebScheme::Http) => self.frames.open(port, scheme).await.map(Some),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::super::fakes::{Repo, app};
    use super::*;

    #[derive(Default)]
    struct Frames(Mutex<Vec<(u16, FrameScheme)>>);

    #[async_trait]
    impl FrameListeners for Frames {
        async fn open(&self, app_port: u16, scheme: FrameScheme) -> Result<u16, DomainError> {
            self.0.lock().unwrap().push((app_port, scheme));
            Ok(40_000)
        }
    }

    #[tokio::test]
    async fn opens_a_listener_for_http_pages_only() {
        let mut secure = app("secure");
        secure.web_scheme = WebScheme::Https;
        let mut bare = app("bare");
        bare.web_port = None;
        let frames = Arc::new(Frames::default());
        let open = OpenAppFrame::new(Arc::new(Repo(vec![app("blog"), secure, bare])), frames.clone());
        let id = |s: &str| AppId::parse(s).unwrap();
        assert_eq!(
            open.execute(&id("blog"), FrameScheme::Https).await.unwrap(),
            Some(40_000)
        );
        assert_eq!(
            open.execute(&id("secure"), FrameScheme::Http).await.unwrap(),
            None
        );
        assert_eq!(open.execute(&id("bare"), FrameScheme::Http).await.unwrap(), None);
        assert!(matches!(
            open.execute(&id("nope"), FrameScheme::Http).await,
            Err(DomainError::NotFound(_))
        ));
        assert_eq!(*frames.0.lock().unwrap(), [(8080, FrameScheme::Https)]);
    }
}
