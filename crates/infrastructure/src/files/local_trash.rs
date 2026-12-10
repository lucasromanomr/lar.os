use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{Entry, EntryKind, RelativePath, Trash, TrashItem};
use sqlx::SqlitePool;

use super::jail::{Jail, ensure_free, entry_at, io_error, kind_of, remove_any, tree_size};
use super::moving::{MoveError, move_path};

/// Trash on the local disk: items wait in `<trash dir>/<id>`, described by a
/// row in `files_trash`.
#[derive(Debug, Clone)]
pub struct LocalTrash {
    jail: Jail,
    dir: PathBuf,
    db: SqlitePool,
    /// Marks the rows this process has claimed (`pending`). A row claimed by an
    /// earlier run was cut short by a crash or restart and gets recovered.
    run: i64,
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
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).map_err(|e| DomainError::external("random source", e))?;
        Ok(Self {
            jail: Jail::open(files_root)?,
            dir: trash_dir,
            db,
            run: i64::from_ne_bytes(bytes) | 1, // never 0, which means "not pending"
        })
    }

    fn slot(&self, id: i64) -> PathBuf {
        self.dir.join(id.to_string())
    }

    /// Claims a visible item for this operation; other requests see `NotFound`
    /// until [`LocalTrash::release`] or [`LocalTrash::forget`].
    async fn claim(&self, id: i64) -> Result<Row, DomainError> {
        sqlx::query_as::<_, Row>(
            "UPDATE files_trash SET pending = ? WHERE id = ? AND pending = 0 \
             RETURNING id, original_path, name, kind, size_bytes, trashed_at",
        )
        .bind(self.run)
        .bind(id)
        .fetch_optional(&self.db)
        .await
        .map_err(db_error)?
        .ok_or_else(|| DomainError::NotFound(format!("trash item {id}")))
    }

    /// Makes a claimed item visible again.
    async fn release(&self, id: i64) -> Result<(), DomainError> {
        sqlx::query("UPDATE files_trash SET pending = 0 WHERE id = ?")
            .bind(id)
            .execute(&self.db)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn forget(&self, id: i64) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM files_trash WHERE id = ?")
            .bind(id)
            .execute(&self.db)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    /// Rows a previous run left claimed: shown again when their slot holds the
    /// item, dropped when it does not (the move never happened or had finished).
    /// A slot that cannot be checked keeps its row and fails the listing.
    async fn recover_interrupted(&self) -> Result<(), DomainError> {
        let stale: Vec<i64> = sqlx::query_scalar("SELECT id FROM files_trash WHERE pending NOT IN (0, ?)")
            .bind(self.run)
            .fetch_all(&self.db)
            .await
            .map_err(db_error)?;
        for id in stale {
            let sql = match tokio::fs::symlink_metadata(self.slot(id)).await {
                Ok(_) => "UPDATE files_trash SET pending = 0 WHERE id = ? AND pending NOT IN (0, ?)",
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    "DELETE FROM files_trash WHERE id = ? AND pending NOT IN (0, ?)"
                }
                Err(e) => return Err(DomainError::external("trash", e)),
            };
            // The predicate is checked again when the statement runs: another
            // listing may have recovered the row meanwhile and a restore or
            // purge claimed it for this run, and that claim must stay.
            sqlx::query(sql)
                .bind(id)
                .bind(self.run)
                .execute(&self.db)
                .await
                .map_err(db_error)?;
        }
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

    async fn restore_claimed(&self, id: i64, path: &RelativePath) -> Result<PathBuf, DomainError> {
        self.make_parents(path).await?;
        let target = self.jail.location(path).await?;
        ensure_free(&target, path).await?;
        match move_path(&self.slot(id), &target).await {
            Ok(()) => {}
            // The item is back in place; only leftovers in the slot remain.
            Err(MoveError::SourceLeft(e)) => tracing::warn!(id, error = %e, "trash slot not fully removed"),
            Err(MoveError::NotMoved(e)) => return Err(io_error(e, path)),
        }
        Ok(target)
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
        // It stays pending (hidden, unclaimable) until the item sits in its slot.
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO files_trash (original_path, name, kind, size_bytes, trashed_at, pending) \
             VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(path.as_str())
        .bind(&item.name)
        .bind(kind.as_str())
        .bind(i64::try_from(size_bytes).unwrap_or(i64::MAX))
        .bind(i64::try_from(secs).unwrap_or(i64::MAX))
        .bind(self.run)
        .fetch_one(&self.db)
        .await
        .map_err(db_error)?;
        match move_path(&from, &self.slot(id)).await {
            Ok(()) => {}
            Err(MoveError::NotMoved(e)) => {
                self.forget(id).await?;
                return Err(io_error(e, path));
            }
            // The whole item is in the trash but part of it is still at the
            // source: keep the row so the copy stays listed and restorable.
            Err(MoveError::SourceLeft(e)) => {
                self.release(id).await?;
                return Err(io_error(e, path));
            }
        }
        self.release(id).await?;
        Ok(TrashItem { id, ..item })
    }

    async fn list(&self) -> Result<Vec<TrashItem>, DomainError> {
        self.recover_interrupted().await?;
        sqlx::query_as::<_, Row>(
            "SELECT id, original_path, name, kind, size_bytes, trashed_at FROM files_trash \
             WHERE pending = 0 ORDER BY trashed_at DESC, id DESC",
        )
        .fetch_all(&self.db)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(Row::into_item)
        .collect()
    }

    async fn restore(&self, id: i64) -> Result<Entry, DomainError> {
        let item = self.claim(id).await?.into_item()?;
        let path = item.original_path;
        match self.restore_claimed(id, &path).await {
            Ok(target) => {
                self.forget(id).await?;
                entry_at(&target, path).await
            }
            Err(e) => {
                self.release(id).await?;
                Err(e)
            }
        }
    }

    async fn purge(&self, id: i64) -> Result<(), DomainError> {
        self.claim(id).await?;
        let slot = self.slot(id);
        let removed = tokio::task::spawn_blocking(move || remove_any(&slot))
            .await
            .map_err(|e| DomainError::external("files", e));
        match removed {
            Ok(Ok(())) => {}
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {}
            Ok(Err(e)) => {
                self.release(id).await?;
                return Err(DomainError::external("trash", e));
            }
            Err(e) => {
                self.release(id).await?;
                return Err(e);
            }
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

    #[tokio::test]
    async fn claimed_items_are_hidden_and_interrupted_ones_recovered() {
        let f = fixture().await;
        let item = f.trash.put(&p("docs/a.txt")).await.unwrap();
        // While one request holds the item, the others cannot see or touch it.
        f.trash.claim(item.id).await.unwrap();
        assert!(f.trash.list().await.unwrap().is_empty());
        assert!(matches!(
            f.trash.purge(item.id).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            f.trash.restore(item.id).await,
            Err(DomainError::NotFound(_))
        ));

        // A new run (after a crash) finds the claim stale: the slot holds the
        // item, so it shows again; a claimed row without a slot is dropped.
        let lost = f.trash.put(&p("docs/sub")).await.unwrap();
        f.trash.claim(lost.id).await.unwrap();
        fs::remove_dir_all(f.bin.join(lost.id.to_string())).unwrap();
        let next_run = LocalTrash {
            run: f.trash.run + 2,
            ..f.trash.clone()
        };
        assert_eq!(next_run.list().await.unwrap(), std::slice::from_ref(&item));
    }

    #[tokio::test]
    async fn recovery_leaves_fresh_claims_alone() {
        let f = fixture().await;
        let kept = f.trash.put(&p("docs/a.txt")).await.unwrap();
        let gone = f.trash.put(&p("docs/sub")).await.unwrap();
        // Another listing already recovered both rows, then this run claimed
        // them again (a restore in progress); the slot of one is already empty.
        f.trash.claim(kept.id).await.unwrap();
        f.trash.claim(gone.id).await.unwrap();
        fs::remove_dir_all(f.bin.join(gone.id.to_string())).unwrap();
        f.trash.recover_interrupted().await.unwrap();
        let pending: Vec<i64> = sqlx::query_scalar("SELECT pending FROM files_trash ORDER BY id")
            .fetch_all(&f.trash.db)
            .await
            .unwrap();
        assert_eq!(pending, [f.trash.run, f.trash.run]);
    }

    #[tokio::test]
    async fn an_unreadable_slot_keeps_its_row() {
        let f = fixture().await;
        let item = f.trash.put(&p("docs/a.txt")).await.unwrap();
        f.trash.claim(item.id).await.unwrap();
        // A trash folder that is a file makes every slot check fail with
        // NotADirectory instead of NotFound.
        let blocked = f._tmp.path().join("blocked");
        fs::write(&blocked, "").unwrap();
        let next_run = LocalTrash {
            run: f.trash.run + 2,
            dir: blocked,
            ..f.trash.clone()
        };
        assert!(next_run.list().await.is_err());
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM files_trash")
            .fetch_one(&f.trash.db)
            .await
            .unwrap();
        assert_eq!(rows, 1);
    }
}
