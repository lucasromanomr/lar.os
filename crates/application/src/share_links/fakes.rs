//! In-memory ports shared by the share-link use-case tests.
#![allow(clippy::unwrap_used)]

use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use futures_util::stream;
use lar_domain::DomainError;
use lar_domain::auth::{Clock, Password, PasswordHasher, SessionToken, TokenSource};
use lar_domain::files::{ByteRange, ByteStream, Download, Entry, EntryKind, RelativePath};
use lar_domain::share_links::{
    ShareContent, ShareLink, ShareLinkDraft, ShareLinkId, ShareLinkInput, ShareLinkRepository, ShareToken,
};

use super::{CreateShareLink, DownloadShared, ListSharedFolder, OpenShare, ShareAccess, UnlockShare};

#[derive(Debug, Default)]
pub struct FakeClock(Mutex<Duration>);

impl FakeClock {
    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000) + *self.0.lock().unwrap()
    }
}

#[derive(Debug, Default)]
pub struct CountingTokens(Mutex<u8>);

impl TokenSource for CountingTokens {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

#[derive(Debug)]
pub struct PlainHasher;

#[async_trait]
impl PasswordHasher for PlainHasher {
    async fn hash(&self, password: &Password) -> Result<String, DomainError> {
        Ok(format!("hashed:{}", password.as_str()))
    }
    async fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        Ok(hash == Some(format!("hashed:{password}").as_str()))
    }
}

#[derive(Debug, Default)]
pub struct MemoryLinks {
    links: Mutex<Vec<(ShareToken, ShareLink)>>,
    grants: Mutex<Vec<(ShareLinkId, ShareToken, SystemTime)>>,
}

impl MemoryLinks {
    pub fn set_max(&self, id: ShareLinkId, max: u32) {
        let mut links = self.links.lock().unwrap();
        links
            .iter_mut()
            .find(|(_, l)| l.id == id)
            .unwrap()
            .1
            .max_downloads = Some(max);
    }
}

#[async_trait]
impl ShareLinkRepository for MemoryLinks {
    async fn create(&self, token: &ShareToken, d: &ShareLinkDraft) -> Result<ShareLink, DomainError> {
        let mut links = self.links.lock().unwrap();
        let link = ShareLink {
            id: links.len() as i64 + 1,
            path: d.path.clone(),
            is_folder: d.is_folder,
            created_at: d.created_at,
            expires_at: d.expires_at,
            password: d.password.clone(),
            max_downloads: d.max_downloads,
            downloads: 0,
        };
        links.push((token.clone(), link.clone()));
        Ok(link)
    }
    async fn list(&self) -> Result<Vec<ShareLink>, DomainError> {
        Ok(self
            .links
            .lock()
            .unwrap()
            .iter()
            .rev()
            .map(|(_, l)| l.clone())
            .collect())
    }
    async fn delete(&self, id: ShareLinkId) -> Result<(), DomainError> {
        let mut links = self.links.lock().unwrap();
        let before = links.len();
        links.retain(|(_, l)| l.id != id);
        if links.len() == before {
            return Err(DomainError::NotFound("share link".into()));
        }
        self.grants.lock().unwrap().retain(|(l, _, _)| *l != id);
        Ok(())
    }
    async fn find_by_token(&self, token: &ShareToken) -> Result<Option<ShareLink>, DomainError> {
        let links = self.links.lock().unwrap();
        Ok(links.iter().find(|(t, _)| t == token).map(|(_, l)| l.clone()))
    }
    async fn count_download(&self, id: ShareLinkId, now: SystemTime) -> Result<bool, DomainError> {
        let mut links = self.links.lock().unwrap();
        let Some((_, link)) = links.iter_mut().find(|(_, l)| l.id == id) else {
            return Ok(false);
        };
        if !link.is_active(now) {
            return Ok(false);
        }
        link.downloads += 1;
        Ok(true)
    }
    async fn add_grant(
        &self,
        id: ShareLinkId,
        grant: &ShareToken,
        _now: SystemTime,
        expires_at: SystemTime,
    ) -> Result<(), DomainError> {
        self.grants.lock().unwrap().push((id, grant.clone(), expires_at));
        Ok(())
    }
    async fn has_grant(
        &self,
        id: ShareLinkId,
        grant: &ShareToken,
        now: SystemTime,
    ) -> Result<bool, DomainError> {
        let grants = self.grants.lock().unwrap();
        Ok(grants
            .iter()
            .any(|(l, g, until)| *l == id && g == grant && now < *until))
    }
}

/// Files root with `a.txt` and `Photos/{sub/, b.jpg}`.
#[derive(Debug)]
pub struct FakeContent(Mutex<Vec<Entry>>);

pub fn entry(path: &str, kind: EntryKind) -> Entry {
    let path = RelativePath::parse(path).unwrap();
    Entry {
        name: path.name().unwrap_or_default().to_owned(),
        path,
        kind,
        size_bytes: 5,
        modified: SystemTime::UNIX_EPOCH,
    }
}

impl Default for FakeContent {
    fn default() -> Self {
        Self(Mutex::new(vec![
            entry("a.txt", EntryKind::File),
            entry("Photos", EntryKind::Dir),
        ]))
    }
}

impl FakeContent {
    pub fn remove(&self, path: &str) {
        self.0.lock().unwrap().retain(|e| e.path.as_str() != path);
    }
}

#[async_trait]
impl ShareContent for FakeContent {
    async fn stat(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        let items = self.0.lock().unwrap();
        let found = items.iter().find(|e| &e.path == path).cloned();
        found.ok_or_else(|| DomainError::NotFound(path.to_string()))
    }
    async fn list(&self, _: &RelativePath, _: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        Ok(vec![
            entry("b.jpg", EntryKind::File),
            entry("sub", EntryKind::Dir),
        ])
    }
    async fn download(
        &self,
        shared: &RelativePath,
        inner: &RelativePath,
        range: Option<ByteRange>,
    ) -> Result<Download, DomainError> {
        if inner.as_str().starts_with("missing") {
            return Err(DomainError::NotFound(inner.to_string()));
        }
        let entry = self.stat(shared).await?;
        let body = ByteStream::new(stream::empty());
        Ok(match range.map(|r| r.resolve(entry.size_bytes)) {
            None => Download::Full { entry, body },
            Some(Some((first, last))) => Download::Partial {
                entry,
                first,
                last,
                body,
            },
            Some(None) => Download::RangeNotSatisfiable {
                size: entry.size_bytes,
            },
        })
    }
}

#[derive(Default)]
pub struct Fakes {
    pub repo: Arc<MemoryLinks>,
    pub content: Arc<FakeContent>,
    pub clock: Arc<FakeClock>,
    pub tokens: Arc<CountingTokens>,
}

impl Fakes {
    pub fn ip(&self) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(192, 168, 0, 10))
    }

    fn access(&self) -> ShareAccess {
        ShareAccess::new(self.repo.clone(), self.clock.clone())
    }

    pub fn create(&self) -> CreateShareLink {
        CreateShareLink::new(
            self.repo.clone(),
            self.content.clone(),
            Arc::new(PlainHasher),
            self.tokens.clone(),
            self.clock.clone(),
        )
    }

    pub fn open(&self) -> OpenShare {
        OpenShare::new(self.access(), self.content.clone())
    }

    pub fn unlock(&self) -> UnlockShare {
        UnlockShare::new(self.access(), Arc::new(PlainHasher), self.tokens.clone())
    }

    pub fn list(&self) -> ListSharedFolder {
        ListSharedFolder::new(self.access(), self.content.clone())
    }

    pub fn download(&self) -> DownloadShared {
        DownloadShared::new(self.access(), self.content.clone())
    }

    /// Creates a link and returns its token.
    pub async fn link(&self, path: &str, password: Option<&str>, expires_in: Option<u64>) -> ShareToken {
        let input = ShareLinkInput {
            path: path.into(),
            expires_in_seconds: expires_in,
            password: password.map(Into::into),
            max_downloads: None,
        };
        self.create().execute(input).await.unwrap().token
    }
}
