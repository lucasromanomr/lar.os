use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{Entry, EntryKind, RelativePath, Trash, TrashItem};
use sqlx::SqlitePool;

use super::jail::{Jail, ensure_free, entry_at, io_error, kind_of, move_path, remove_any, tree_size};

/// Trash on the local disk: items wait in `<trash dir>/<id>`, described by a
/// row in `files_trash`.
#[derive(Debug, Clone)]
pub struct LocalTrash {
    jail: Jail,
    dir: PathBuf,
    db: SqlitePool,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    original_path: String,
    name: String,
    kind: String,
    size_bytes: i64,
    trashed_at: i64,
}

impl Row {
    fn into_item(self) -> Result<TrashItem, DomainError> {
        let corrupt = || DomainError::external("database", format!("bad files_trash row {}", self.id));
        Ok(TrashItem {
            id: self.id,
            original_path: RelativePath::parse(&self.original_path).map_err(|_| corrupt())?,
            kind: EntryKind::parse(&self.kind).ok_or_else(corrupt)?,
            size_bytes: u64::try_from(self.size_bytes).unwrap_or_default(),
            trashed_at: SystemTime::UNIX_EPOCH
                + Duration::from_secs(u64::try_from(self.trashed_at).unwrap_or_default()),
            name: self.name,
        })
    }
}

fn db_error(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

impl LocalTrash {
    /// Creates both folders if missing. Blocking: call at start-up.
    pub fn open(files_root: &Path, trash_dir: PathBuf, db: SqlitePool) -> Result<Self, DomainError> {
        std::fs::create_dir_all(&trash_dir).map_err(|e| DomainError::external("trash folder", e))?;
        Ok(Self {
            jail: Jail::open(files_root)?,
            dir: trash_dir,
            db,
        })
    }

    fn slot(&self, id: i64) -> PathBuf {
        self.dir.join(id.to_string())
    }

    async fn row(&self, id: i64) -> Result<Row, DomainError> {
        sqlx::query_as::<_, Row>(
            "SELECT id, original_path, name, kind, size_bytes, trashed_at FROM files_trash WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.db)
        .await
        .map_err(db_error)?
        .ok_or_else(|| DomainError::NotFound(format!("trash item {id}")))
    }

    async fn forget(&self, id: i64) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM files_trash WHERE id = ?")
            .bind(id)
            .execute(&self.db)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    /// Recreates the missing folders above `path`, each one checked to stay inside the root.
    async fn make_parents(&self, path: &RelativePath) -> Result<(), DomainError> {
        for dir in path.parent().unwrap_or_default().ancestors_and_self() {
            let location = self.jail.location(&dir).await?;
            match tokio::fs::create_dir(&location).await {
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(io_error(e, &dir)),
                _ => {}
            }
        }
        Ok(())
    }
}

#[async_trait]
impl Trash for LocalTrash {
    async fn put(&self, path: &RelativePath) -> Result<TrashItem, DomainError> {
        let from = self.jail.location(path).await?;
        let meta = tokio::fs::symlink_metadata(&from)
            .await
            .map_err(|e| io_error(e, path))?;
        let kind = kind_of(meta.file_type());
        let size_bytes = if kind == EntryKind::Dir {
            let dir = from.clone();
            tokio::task::spawn_blocking(move || tree_size(&dir))
                .await
                .map_err(|e| DomainError::external("files", e))?
                .map_err(|e| io_error(e, path))?
        } else {
            meta.len()
        };
        let trashed_at = SystemTime::now();
        let secs = trashed_at
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let item = TrashItem {
            id: 0,
            original_path: path.clone(),
            name: path.name().unwrap_or_default().to_owned(),
            kind,
            size_bytes,
            trashed_at: SystemTime::UNIX_EPOCH + Duration::from_secs(secs),
        };

        // The row first: its AUTOINCREMENT id names the slot and is never reused.
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO files_trash (original_path, name, kind, size_bytes, trashed_at) \
             VALUES (?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(path.as_str())
        .bind(&item.name)
        .bind(kind.as_str())
        .bind(i64::try_from(size_bytes).unwrap_or(i64::MAX))
        .bind(i64::try_from(secs).unwrap_or(i64::MAX))
        .fetch_one(&self.db)
        .await
        .map_err(db_error)?;
        if let Err(e) = move_path(&from, &self.slot(id)).await {
            self.forget(id).await?;
            return Err(io_error(e, path));
        }
        Ok(TrashItem { id, ..item })
    }

    async fn list(&self) -> Result<Vec<TrashItem>, DomainError> {
        sqlx::query_as::<_, Row>(
            "SELECT id, original_path, name, kind, size_bytes, trashed_at FROM files_trash \
             ORDER BY trashed_at DESC, id DESC",
        )
        .fetch_all(&self.db)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(Row::into_item)
        .collect()
    }

    async fn restore(&self, id: i64) -> Result<Entry, DomainError> {
        let item = self.row(id).await?.into_item()?;
        let path = item.original_path;
        self.make_parents(&path).await?;
        let target = self.jail.location(&path).await?;
        ensure_free(&target, &path).await?;
        move_path(&self.slot(id), &target)
            .await
            .map_err(|e| io_error(e, &path))?;
        self.forget(id).await?;
        entry_at(&target, path).await
    }

    async fn purge(&self, id: i64) -> Result<(), DomainError> {
        self.row(id).await?;
        let slot = self.slot(id);
        match tokio::task::spawn_blocking(move || remove_any(&slot))
            .await
            .map_err(|e| DomainError::external("files", e))?
        {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(DomainError::external("trash", e));
            }
            _ => {}
        }
        self.forget(id).await
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::db;

    struct Fixture {
        _tmp: tempfile::TempDir,
        root: PathBuf,
        bin: PathBuf,
        trash: LocalTrash,
    }

    async fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let bin = tmp.path().join("data/trash");
        fs::create_dir_all(root.join("docs/sub")).unwrap();
        fs::write(root.join("docs/a.txt"), "hello").unwrap();
        fs::write(root.join("docs/sub/b.txt"), "abc").unwrap();
        fs::create_dir_all(tmp.path().join("outside")).unwrap();
        fs::write(tmp.path().join("outside/secret"), "s").unwrap();
        std::os::unix::fs::symlink(tmp.path().join("outside"), root.join("out")).unwrap();
        let trash = LocalTrash::open(&root, bin.clone(), db::memory().await.unwrap()).unwrap();
        Fixture {
            _tmp: tmp,
            root,
            bin,
            trash,
        }
    }

    fn p(raw: &str) -> RelativePath {
        RelativePath::parse(raw).unwrap()
    }

    #[tokio::test]
    async fn round_trip_through_the_trash() {
        let f = fixture().await;
        let item = f.trash.put(&p("docs/a.txt")).await.unwrap();
        assert_eq!(
            (item.name.as_str(), item.kind, item.size_bytes),
            ("a.txt", EntryKind::File, 5)
        );
        assert!(!f.root.join("docs/a.txt").exists());
        assert_eq!(
            fs::read_to_string(f.bin.join(item.id.to_string())).unwrap(),
            "hello"
        );
        assert_eq!(f.trash.list().await.unwrap(), std::slice::from_ref(&item));

        let entry = f.trash.restore(item.id).await.unwrap();
        assert_eq!(entry.path.as_str(), "docs/a.txt");
        assert_eq!(fs::read_to_string(f.root.join("docs/a.txt")).unwrap(), "hello");
        assert!(f.trash.list().await.unwrap().is_empty());
        assert!(matches!(
            f.trash.restore(item.id).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn folders_count_their_contents_and_restore_recreates_parents() {
        let f = fixture().await;
        let sub = f.trash.put(&p("docs/sub")).await.unwrap();
        assert_eq!((sub.kind, sub.size_bytes), (EntryKind::Dir, 3));
        let docs = f.trash.put(&p("docs")).await.unwrap();
        assert_ne!(docs.id, sub.id);
        assert_eq!(f.trash.list().await.unwrap().len(), 2);

        f.trash.restore(sub.id).await.unwrap();
        assert_eq!(fs::read_to_string(f.root.join("docs/sub/b.txt")).unwrap(), "abc");
        // docs/ exists again, so restoring the old docs clashes.
        assert!(matches!(
            f.trash.restore(docs.id).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(
            f.bin.join(docs.id.to_string()).exists(),
            "a failed restore keeps the item"
        );
    }

    #[tokio::test]
    async fn purge_deletes_for_good() {
        let f = fixture().await;
        let item = f.trash.put(&p("docs")).await.unwrap();
        f.trash.purge(item.id).await.unwrap();
        assert!(!f.bin.join(item.id.to_string()).exists());
        assert!(f.trash.list().await.unwrap().is_empty());
        assert!(matches!(
            f.trash.purge(item.id).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn refuses_missing_and_escaping_paths() {
        let f = fixture().await;
        assert!(matches!(
            f.trash.put(&p("nope")).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            f.trash.put(&p("out/secret")).await,
            Err(DomainError::Forbidden)
        ));
        assert!(
            f.trash.list().await.unwrap().is_empty(),
            "failed puts leave no rows"
        );
        // The link itself can be trashed; its target stays.
        let link = f.trash.put(&p("out")).await.unwrap();
        assert_eq!(link.kind, EntryKind::Symlink);
        f.trash.purge(link.id).await.unwrap();
        assert!(f._tmp.path().join("outside/secret").exists());
    }
}
