//! A member's view of the one shared trash: paths are relative to their home folder,
//! and only items that were inside it are listed, restored or purged.
//!
//! There is a single [`super::LocalTrash`] per server (it owns the recovery of half-done
//! moves), so a home is a filter over it rather than a trash of its own.

use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{Entry, RelativePath, Trash, TrashItem};

/// [`Trash`] seen from inside `home`.
#[derive(Clone)]
pub struct HomeTrash {
    inner: Arc<dyn Trash>,
    home: RelativePath,
}

impl std::fmt::Debug for HomeTrash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HomeTrash")
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
}

impl HomeTrash {
    /// Wraps the server's trash for the folder `home` (relative to the files root).
    pub fn new(inner: Arc<dyn Trash>, home: RelativePath) -> Self {
        Self { inner, home }
    }

    fn inside(&self, mut item: TrashItem) -> Option<TrashItem> {
        item.original_path = item.original_path.below(&self.home)?;
        // The home folder itself is not the member's to see in their trash.
        (!item.original_path.is_root()).then_some(item)
    }

    /// Refuses ids of items from outside the home, as if they did not exist.
    async fn own(&self, id: i64) -> Result<(), DomainError> {
        let items = self.inner.list().await?;
        match items
            .into_iter()
            .find(|i| i.id == id)
            .and_then(|i| self.inside(i))
        {
            Some(_) => Ok(()),
            None => Err(DomainError::NotFound(format!("trash item {id}"))),
        }
    }
}

#[async_trait]
impl Trash for HomeTrash {
    async fn put(&self, path: &RelativePath) -> Result<TrashItem, DomainError> {
        if path.is_root() {
            return Err(DomainError::Invalid("the home folder cannot be deleted".into()));
        }
        let item = self.inner.put(&self.home.join(path)).await?;
        self.inside(item)
            .ok_or_else(|| DomainError::NotFound(path.to_string()))
    }

    async fn list(&self) -> Result<Vec<TrashItem>, DomainError> {
        let items = self.inner.list().await?;
        Ok(items.into_iter().filter_map(|i| self.inside(i)).collect())
    }

    async fn restore(&self, id: i64) -> Result<Entry, DomainError> {
        self.own(id).await?;
        let mut entry = self.inner.restore(id).await?;
        entry.path = entry
            .path
            .below(&self.home)
            .ok_or_else(|| DomainError::NotFound(format!("trash item {id}")))?;
        Ok(entry)
    }

    async fn purge(&self, id: i64) -> Result<(), DomainError> {
        self.own(id).await?;
        self.inner.purge(id).await
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::db;
    use crate::files::LocalTrash;

    fn p(raw: &str) -> RelativePath {
        RelativePath::parse(raw).unwrap()
    }

    #[tokio::test]
    async fn a_home_sees_and_touches_only_its_own_items() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        fs::create_dir_all(root.join("Users/ana/docs")).unwrap();
        fs::write(root.join("Users/ana/docs/a.txt"), "a").unwrap();
        fs::write(root.join("admin.txt"), "x").unwrap();
        let shared: Arc<dyn Trash> =
            Arc::new(LocalTrash::open(&root, tmp.path().join("bin"), db::memory().await.unwrap()).unwrap());
        let ana = HomeTrash::new(shared.clone(), p("Users/ana"));

        let mine = ana.put(&p("docs/a.txt")).await.unwrap();
        assert_eq!(mine.original_path, p("docs/a.txt"));
        let admins = shared.put(&p("admin.txt")).await.unwrap();

        let listed: Vec<_> = ana.list().await.unwrap().into_iter().map(|i| i.id).collect();
        assert_eq!(listed, [mine.id]);
        assert!(matches!(
            ana.purge(admins.id).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            ana.restore(admins.id).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(ana.put(&RelativePath::root()).await.is_err());

        let back = ana.restore(mine.id).await.unwrap();
        assert_eq!(back.path, p("docs/a.txt"));
        assert!(root.join("Users/ana/docs/a.txt").exists());
    }
}
