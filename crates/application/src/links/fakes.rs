//! In-memory link store for the use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::links::{Link, LinkIcon, LinkStore, LinkTitle, LinkUrl, NewLink};

#[derive(Default)]
pub struct MemoryLinks(Mutex<Vec<Link>>);

pub fn new_link(title: &str, url: &str) -> NewLink {
    NewLink {
        title: LinkTitle::parse(title).unwrap(),
        url: LinkUrl::parse(url).unwrap(),
        icon: LinkIcon::Favicon,
    }
}

#[async_trait]
impl LinkStore for MemoryLinks {
    async fn list(&self) -> Result<Vec<Link>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn add(&self, link: &NewLink) -> Result<Link, DomainError> {
        let mut links = self.0.lock().unwrap();
        let id = links.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let saved = Link {
            id,
            title: link.title.clone(),
            url: link.url.clone(),
            icon: link.icon.clone(),
            created_at: SystemTime::UNIX_EPOCH,
        };
        links.push(saved.clone());
        Ok(saved)
    }

    async fn update(&self, id: i64, link: &NewLink) -> Result<Link, DomainError> {
        let mut links = self.0.lock().unwrap();
        let saved = links
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("link {id}")))?;
        saved.title = link.title.clone();
        saved.url = link.url.clone();
        saved.icon = link.icon.clone();
        Ok(saved.clone())
    }

    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let mut links = self.0.lock().unwrap();
        let before = links.len();
        links.retain(|l| l.id != id);
        if links.len() == before {
            return Err(DomainError::NotFound(format!("link {id}")));
        }
        Ok(())
    }
}

/// Hands out a fixed picture and records what was asked for.
#[derive(Default)]
pub struct FakeIcons(pub Mutex<Vec<String>>);

pub fn gif() -> lar_domain::links::IconImage {
    lar_domain::links::IconImage::from_bytes(b"GIF89a".to_vec()).unwrap()
}

#[async_trait]
impl lar_domain::links::IconFetcher for FakeIcons {
    async fn site_icon(&self, page: &LinkUrl) -> Result<lar_domain::links::IconImage, DomainError> {
        self.0.lock().unwrap().push(format!("site {page}"));
        Ok(gif())
    }

    async fn image(&self, url: &LinkUrl) -> Result<lar_domain::links::IconImage, DomainError> {
        self.0.lock().unwrap().push(format!("image {url}"));
        Ok(gif())
    }
}
