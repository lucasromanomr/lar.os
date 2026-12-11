use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::links::{IconFetcher, IconImage, LinkIcon, LinkStore, LinkUrl};

/// Use case: the picture a link tile shows, fetched from the site or the chosen address.
#[derive(Clone)]
pub struct LinkIconImage {
    store: Arc<dyn LinkStore>,
    fetcher: Arc<dyn IconFetcher>,
}

impl std::fmt::Debug for LinkIconImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkIconImage").finish_non_exhaustive()
    }
}

impl LinkIconImage {
    pub fn new(store: Arc<dyn LinkStore>, fetcher: Arc<dyn IconFetcher>) -> Self {
        Self { store, fetcher }
    }

    /// The icon of saved link `id`. `NotFound` for an unknown link or a plain (glyph) tile.
    pub async fn execute(&self, id: i64) -> Result<IconImage, DomainError> {
        let link = self
            .store
            .list()
            .await?
            .into_iter()
            .find(|l| l.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("link {id}")))?;
        self.preview(&link.url, &link.icon).await
    }

    /// The icon a link to `page` would show with `icon`, before it is saved (the edit dialog).
    pub async fn preview(&self, page: &LinkUrl, icon: &LinkIcon) -> Result<IconImage, DomainError> {
        match icon {
            LinkIcon::Favicon => self.fetcher.site_icon(page).await,
            LinkIcon::Image(url) => self.fetcher.image(url).await,
            LinkIcon::Glyph => Err(DomainError::NotFound("a plain tile has no picture".into())),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::fakes::{FakeIcons, MemoryLinks, new_link};
    use super::*;

    #[tokio::test]
    async fn asks_the_site_or_the_chosen_picture() {
        let store = Arc::new(MemoryLinks::default());
        let icons = Arc::new(FakeIcons::default());
        let mut logo = new_link("Logo", "https://example.com/app");
        logo.icon = LinkIcon::parse("image", Some("https://cdn.example.com/logo.png")).unwrap();
        let mut plain = new_link("Plain", "https://plain.example.com");
        plain.icon = LinkIcon::Glyph;
        let site = store
            .add(&new_link("Router", "http://192.168.1.1"))
            .await
            .unwrap();
        let logo = store.add(&logo).await.unwrap();
        let plain = store.add(&plain).await.unwrap();
        let get = LinkIconImage::new(store, icons.clone());

        assert!(get.execute(site.id).await.is_ok());
        assert!(get.execute(logo.id).await.is_ok());
        assert!(matches!(
            get.execute(plain.id).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(get.execute(99).await, Err(DomainError::NotFound(_))));
        assert_eq!(
            *icons.0.lock().unwrap(),
            [
                "site http://192.168.1.1",
                "image https://cdn.example.com/logo.png"
            ]
        );
    }
}
