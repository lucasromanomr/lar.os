use std::io::SeekFrom;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{
    ByteRange, ByteStream, Download, Entry, FileName, FileStore, RelativePath, UploadTagScope,
};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio_util::io::{ReaderStream, StreamReader};

use super::jail::{Jail, ensure_free, entry_at, entry_from, io_error};
use super::moving::move_path;

/// Chunk size of downloads: large enough for video, small enough for a Pi.
const CHUNK: usize = 64 * 1024;
// shortcut: lists at most 10k entries per folder; paginate if someone hits it.
const MAX_ENTRIES: usize = 10_000;

/// The files root on the local disk.
#[derive(Debug, Clone)]
pub struct LocalFileStore {
    pub(super) jail: Jail,
    pub(super) upload_scope: Option<UploadTagScope>,
}

impl LocalFileStore {
    /// Creates `root` if missing. Blocking: call at start-up.
    pub fn open(root: &Path) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(root)?,
            upload_scope: None,
        })
    }

    /// A read-write view of the folder `dir`, used as its own root: every path
    /// given to it stays inside `dir` (symlinks included) and the entries it
    /// returns are relative to `dir`. Used by public share links.
    pub async fn scoped(&self, dir: &RelativePath) -> Result<Self, DomainError> {
        Ok(Self {
            jail: self.jail.scoped(dir).await?,
            upload_scope: None,
        })
    }

    /// The item at `path`, its symlinks followed (inside the root only).
    pub async fn stat(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        let real = self.jail.real(path).await?;
        let meta = tokio::fs::metadata(&real).await.map_err(|e| io_error(e, path))?;
        Ok(entry_from(path.clone(), &meta))
    }
}

/// Only regular files download: folders, FIFOs, sockets and devices are refused.
fn regular_file(meta: &std::fs::Metadata, path: &RelativePath) -> Result<(), DomainError> {
    if meta.is_dir() {
        return Err(DomainError::Invalid(format!("{path} is a folder")));
    }
    if !meta.is_file() {
        return Err(DomainError::Invalid(format!("{path} is not a regular file")));
    }
    Ok(())
}

#[async_trait]
impl FileStore for LocalFileStore {
    async fn list(&self, dir: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        let real = self.jail.real_dir(dir).await?;
        let mut read = tokio::fs::read_dir(&real).await.map_err(|e| io_error(e, dir))?;
        let mut entries = Vec::new();
        while let Some(item) = read.next_entry().await.map_err(|e| io_error(e, dir))? {
            if entries.len() == MAX_ENTRIES {
                break;
            }
            // shortcut: names that are not UTF-8 are skipped; the API speaks UTF-8 only.
            let Some(name) = item.file_name().to_str().and_then(|n| FileName::parse(n).ok()) else {
                continue;
            };
            let path = dir.child(&name);
            // DirEntry::metadata does not follow symlinks, so links list as links.
            match item.metadata().await {
                Ok(meta) => entries.push(entry_from(path, &meta)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} // deleted meanwhile
                Err(e) => return Err(io_error(e, &path)),
            }
        }
        Ok(entries)
    }

    async fn download(&self, path: &RelativePath, range: Option<ByteRange>) -> Result<Download, DomainError> {
        let real = self.jail.real(path).await?;
        // Checked before opening: opening a FIFO for reading blocks until a writer shows up.
        let meta = tokio::fs::metadata(&real).await.map_err(|e| io_error(e, path))?;
        regular_file(&meta, path)?;
        let mut file = tokio::fs::File::open(&real)
            .await
            .map_err(|e| io_error(e, path))?;
        let meta = file.metadata().await.map_err(|e| io_error(e, path))?;
        regular_file(&meta, path)?;
        let entry = entry_from(path.clone(), &meta);
        let Some(range) = range else {
            // Never more than the announced Content-Length, even if the file grows meanwhile.
            let body = ByteStream::new(ReaderStream::with_capacity(file.take(entry.size_bytes), CHUNK));
            return Ok(Download::Full { entry, body });
        };
        let Some((first, last)) = range.resolve(entry.size_bytes) else {
            return Ok(Download::RangeNotSatisfiable {
                size: entry.size_bytes,
            });
        };
        file.seek(SeekFrom::Start(first))
            .await
            .map_err(|e| io_error(e, path))?;
        let body = ByteStream::new(ReaderStream::with_capacity(file.take(last - first + 1), CHUNK));
        Ok(Download::Partial {
            entry,
            first,
            last,
            body,
        })
    }

    async fn upload(
        &self,
        dir: &RelativePath,
        name: &FileName,
        overwrite: bool,
        body: ByteStream,
    ) -> Result<Entry, DomainError> {
        let real_dir = self.jail.real_dir(dir).await?;
        let rule = self
            .allowed_scope(dir, &real_dir)
            .map(|scope| (scope, name.clone()));
        let path = dir.child(name);
        let target = real_dir.join(name.as_str());
        let replaced = match tokio::fs::symlink_metadata(&target).await {
            Ok(meta) if meta.is_dir() => return Err(DomainError::Conflict(format!("{path} is a folder"))),
            Ok(_) if !overwrite => return Err(DomainError::Conflict(format!("{path} already exists"))),
            Ok(meta) if meta.is_file() => Some(meta),
            _ => None,
        };

        // Stage on the destination filesystem so publication is atomic. The
        // directory stays private even after the finished file gets its mode.
        let (staging, temp) = tokio::task::spawn_blocking(move || {
            let staging = tempfile::Builder::new()
                .prefix(".lar-upload-")
                .permissions(std::fs::Permissions::from_mode(0o700))
                .tempdir_in(real_dir)?;
            let temp = tempfile::NamedTempFile::new_in(staging.path())?;
            Ok::<_, std::io::Error>((staging, temp))
        })
        .await
        .map_err(|e| DomainError::external("files", e))?
        .map_err(|e| io_error(e, dir))?;
        let std_file = temp.as_file().try_clone().map_err(|e| io_error(e, &path))?;
        let mut file = tokio::fs::File::from_std(std_file);
        let mut reader = StreamReader::new(body);
        tokio::io::copy(&mut reader, &mut file)
            .await
            .map_err(|e| DomainError::external("upload", e))?;
        file.flush().await.map_err(|e| io_error(e, &path))?;
        drop(file);

        let to = target.clone();
        tokio::task::spawn_blocking(move || {
            let _staging = staging;
            let uploaded = temp.as_file();
            if let Some(old) = &replaced {
                keep_owner_and_mode(uploaded, old);
            } else {
                // Setting the final mode explicitly keeps uploads readable
                // when the service uses a private umask for its own data.
                uploaded.set_permissions(std::fs::Permissions::from_mode(0o644))?;
            }
            if let Some((scope, name)) = rule {
                super::upload_tags::tag_staged(&to, uploaded, &name, scope, replaced.is_some());
            }
            uploaded.sync_all()?;
            if overwrite {
                temp.persist(to)
            } else {
                temp.persist_noclobber(to)
            }
            .map_err(|e| e.error)
        })
        .await
        .map_err(|e| DomainError::external("files", e))?
        .map_err(|e| io_error(e, &path))?;
        entry_at(&target, path).await
    }

    async fn create_dir(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        let location = self.jail.location(path).await?;
        tokio::fs::create_dir(&location)
            .await
            .map_err(|e| io_error(e, path))?;
        entry_at(&location, path.clone()).await
    }

    async fn rename(&self, path: &RelativePath, new_name: &FileName) -> Result<Entry, DomainError> {
        let from = self.jail.location(path).await?;
        tokio::fs::symlink_metadata(&from)
            .await
            .map_err(|e| io_error(e, path))?;
        let new_path = path.parent().unwrap_or_default().child(new_name);
        let to = from.with_file_name(new_name.as_str());
        // shortcut: check then rename, two racing renames to one name can overwrite; renameat2(NOREPLACE) fixes it.
        ensure_free(&to, &new_path).await?;
        tokio::fs::rename(&from, &to)
            .await
            .map_err(|e| io_error(e, path))?;
        entry_at(&to, new_path).await
    }

    async fn move_into(&self, from: &RelativePath, to_dir: &RelativePath) -> Result<Entry, DomainError> {
        let source = self.jail.location(from).await?;
        tokio::fs::symlink_metadata(&source)
            .await
            .map_err(|e| io_error(e, from))?;
        let dir = self.jail.real_dir(to_dir).await?;
        if dir.starts_with(&source) {
            return Err(DomainError::Invalid(
                "a folder cannot be moved into itself".into(),
            ));
        }
        let name = FileName::parse(from.name().unwrap_or_default())?;
        let new_path = to_dir.child(&name);
        let target = dir.join(name.as_str());
        ensure_free(&target, &new_path).await?;
        move_path(&source, &target)
            .await
            .map_err(|e| io_error(e.into_io(), from))?;
        entry_at(&target, new_path).await
    }
}

/// A replaced file keeps its owner and permissions (an edited script stays executable, a
/// file of a Samba user stays theirs). Best effort: without the rights to change the owner,
/// the new file keeps LarOS's.
fn keep_owner_and_mode(new: &std::fs::File, old: &std::fs::Metadata) {
    use std::os::unix::fs::MetadataExt;
    let _ = std::os::unix::fs::fchown(new, Some(old.uid()), Some(old.gid()));
    let _ = new.set_permissions(std::fs::Permissions::from_mode(old.mode() & 0o777));
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use bytes::Bytes;
    use futures_util::{StreamExt, stream};
    use lar_domain::files::EntryKind;

    use super::*;

    struct Fixture {
        _tmp: tempfile::TempDir,
        root: std::path::PathBuf,
        outside: std::path::PathBuf,
        store: LocalFileStore,
    }

    /// root/{docs/a.txt, docs/B.txt, empty/, inner -> docs, out -> outside/, pw -> outside/secret.txt}
    fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let outside = tmp.path().join("outside");
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::create_dir_all(root.join("empty")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(root.join("docs/a.txt"), "hello world").unwrap();
        fs::write(root.join("docs/B.txt"), "b").unwrap();
        fs::write(outside.join("secret.txt"), "secret").unwrap();
        symlink(root.join("docs"), root.join("inner")).unwrap();
        symlink(&outside, root.join("out")).unwrap();
        symlink(outside.join("secret.txt"), root.join("pw")).unwrap();
        let store = LocalFileStore::open(&root).unwrap();
        Fixture {
            _tmp: tmp,
            root,
            outside,
            store,
        }
    }

    fn p(raw: &str) -> RelativePath {
        RelativePath::parse(raw).unwrap()
    }

    fn n(raw: &str) -> FileName {
        FileName::parse(raw).unwrap()
    }

    fn body(parts: &[&'static str]) -> ByteStream {
        let chunks: Vec<_> = parts
            .iter()
            .map(|s| Ok(Bytes::from_static(s.as_bytes())))
            .collect();
        ByteStream::new(stream::iter(chunks))
    }

    async fn read_all(body: ByteStream) -> String {
        let chunks: Vec<_> = body.map(|c| c.unwrap()).collect().await;
        String::from_utf8(chunks.concat()).unwrap()
    }

    async fn content(store: &LocalFileStore, path: &str, range: Option<ByteRange>) -> String {
        match store.download(&p(path), range).await.unwrap() {
            Download::Full { body, .. } | Download::Partial { body, .. } => read_all(body).await,
            Download::RangeNotSatisfiable { .. } => panic!("unsatisfiable"),
        }
    }

    fn forbidden<T: std::fmt::Debug>(r: Result<T, DomainError>) {
        assert!(
            matches!(r, Err(DomainError::Forbidden)),
            "expected Forbidden, got {r:?}"
        );
    }

    #[tokio::test]
    async fn scoped_store_never_leaves_its_folder() {
        let f = fixture();
        symlink(f.root.join("empty"), f.root.join("docs/sibling")).unwrap();
        let docs = f.store.scoped(&p("docs")).await.unwrap();
        let mut names: Vec<_> = docs.list(&RelativePath::root()).await.unwrap();
        names.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(names[0].path.as_str(), "B.txt");
        assert_eq!(content(&docs, "a.txt", None).await, "hello world");
        // A link to elsewhere in the files root is outside the scoped folder.
        forbidden(docs.list(&p("sibling")).await);
        forbidden(f.store.scoped(&p("out")).await);
        assert!(f.store.scoped(&p("docs/a.txt")).await.is_err());
    }

    #[tokio::test]
    async fn stat_follows_links_inside_the_root_only() {
        let f = fixture();
        let entry = f.store.stat(&p("inner")).await.unwrap();
        assert_eq!((entry.name.as_str(), entry.kind), ("inner", EntryKind::Dir));
        assert_eq!(f.store.stat(&p("docs/a.txt")).await.unwrap().size_bytes, 11);
        forbidden(f.store.stat(&p("pw")).await);
        assert!(matches!(
            f.store.stat(&p("nope")).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[test]
    fn open_creates_a_missing_root() {
        let tmp = tempfile::tempdir().unwrap();
        LocalFileStore::open(&tmp.path().join("a/b")).unwrap();
        assert!(tmp.path().join("a/b").is_dir());
    }

    #[tokio::test]
    async fn lists_items_without_following_links() {
        let f = fixture();
        let mut entries = f.store.list(&RelativePath::root()).await.unwrap();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let kinds: Vec<_> = entries.iter().map(|e| (e.name.as_str(), e.kind)).collect();
        assert_eq!(
            kinds,
            [
                ("docs", EntryKind::Dir),
                ("empty", EntryKind::Dir),
                ("inner", EntryKind::Symlink),
                ("out", EntryKind::Symlink),
                ("pw", EntryKind::Symlink),
            ]
        );
        let docs = f.store.list(&p("docs")).await.unwrap();
        let a = docs.iter().find(|e| e.name == "a.txt").unwrap();
        assert_eq!((a.path.as_str(), a.size_bytes), ("docs/a.txt", 11));
        assert_eq!(
            f.store.list(&p("inner")).await.unwrap().len(),
            2,
            "links inside the root work"
        );
    }

    #[tokio::test]
    async fn listing_errors() {
        let f = fixture();
        assert!(matches!(
            f.store.list(&p("nope")).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            f.store.list(&p("docs/a.txt")).await,
            Err(DomainError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn symlinks_cannot_escape_the_root() {
        let f = fixture();
        forbidden(f.store.list(&p("out")).await);
        forbidden(f.store.download(&p("out/secret.txt"), None).await);
        forbidden(f.store.download(&p("pw"), None).await);
        forbidden(f.store.upload(&p("out"), &n("x"), true, body(&["x"])).await);
        forbidden(
            f.store
                .upload(&p("out/deeper"), &n("x"), true, body(&["x"]))
                .await,
        );
        forbidden(f.store.create_dir(&p("out/new")).await);
        forbidden(f.store.rename(&p("out/secret.txt"), &n("y")).await);
        forbidden(
            f.store
                .move_into(&p("out/secret.txt"), &RelativePath::root())
                .await,
        );
        forbidden(f.store.move_into(&p("docs/a.txt"), &p("out")).await);
        assert!(!f.outside.join("x").exists());
        assert!(!f.outside.join("new").exists());
        assert!(!f.outside.join("a.txt").exists());
        assert_eq!(
            fs::read_to_string(f.outside.join("secret.txt")).unwrap(),
            "secret"
        );
    }

    #[tokio::test]
    async fn an_escaping_link_is_handled_as_the_link_itself() {
        let f = fixture();
        let entry = f.store.rename(&p("pw"), &n("pw2")).await.unwrap();
        assert_eq!(entry.kind, EntryKind::Symlink);
        assert!(fs::symlink_metadata(f.root.join("pw2")).unwrap().is_symlink());
        assert_eq!(
            fs::read_to_string(f.outside.join("secret.txt")).unwrap(),
            "secret"
        );
        // Overwriting a link replaces the link, never writes through it.
        f.store
            .upload(&RelativePath::root(), &n("pw2"), true, body(&["new"]))
            .await
            .unwrap();
        assert_eq!(
            fs::read_to_string(f.outside.join("secret.txt")).unwrap(),
            "secret"
        );
        assert_eq!(fs::read_to_string(f.root.join("pw2")).unwrap(), "new");
    }

    #[tokio::test]
    async fn downloads_whole_files_and_ranges() {
        let f = fixture();
        assert_eq!(content(&f.store, "docs/a.txt", None).await, "hello world");
        assert_eq!(content(&f.store, "inner/a.txt", None).await, "hello world");
        let range = |start, end| Some(ByteRange::From { start, end });
        assert_eq!(content(&f.store, "docs/a.txt", range(0, Some(4))).await, "hello");
        assert_eq!(content(&f.store, "docs/a.txt", range(6, None)).await, "world");
        assert_eq!(
            content(&f.store, "docs/a.txt", range(6, Some(100))).await,
            "world"
        );
        assert_eq!(
            content(&f.store, "docs/a.txt", Some(ByteRange::Last(3))).await,
            "rld"
        );
        match f
            .store
            .download(&p("docs/a.txt"), range(3, Some(4)))
            .await
            .unwrap()
        {
            Download::Partial {
                entry, first, last, ..
            } => {
                assert_eq!((entry.size_bytes, first, last), (11, 3, 4));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            f.store.download(&p("docs/a.txt"), range(11, None)).await.unwrap(),
            Download::RangeNotSatisfiable { size: 11 }
        ));
        assert!(matches!(
            f.store.download(&p("docs"), None).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            f.store.download(&p("nope"), None).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn fifos_are_refused_without_blocking() {
        let f = fixture();
        let fifo = f.root.join("docs/pipe");
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &fifo,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::from_raw_mode(0o600),
            0,
        )
        .unwrap();
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            f.store.download(&p("docs/pipe"), None),
        )
        .await
        .expect("download blocked on a FIFO");
        assert!(matches!(result, Err(DomainError::Invalid(_))));
    }

    #[tokio::test]
    async fn full_downloads_stop_at_the_announced_size() {
        use std::io::Write as _;
        let f = fixture();
        let Download::Full { entry, body } = f.store.download(&p("docs/a.txt"), None).await.unwrap() else {
            panic!("expected a full download");
        };
        fs::OpenOptions::new()
            .append(true)
            .open(f.root.join("docs/a.txt"))
            .unwrap()
            .write_all(b" and more")
            .unwrap();
        assert_eq!(read_all(body).await.len() as u64, entry.size_bytes);
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn uploads_are_atomic_and_never_clobber_by_accident() {
        let f = fixture();
        let entry = f
            .store
            .upload(&p("empty"), &n("new.txt"), false, body(&["ab", "cd"]))
            .await
            .unwrap();
        assert_eq!((entry.path.as_str(), entry.size_bytes), ("empty/new.txt", 4));
        assert_eq!(fs::read_to_string(f.root.join("empty/new.txt")).unwrap(), "abcd");
        let mode = fs::metadata(f.root.join("empty/new.txt"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o644);

        let clash = f.store.upload(&p("docs"), &n("a.txt"), false, body(&["x"])).await;
        assert!(matches!(clash, Err(DomainError::Conflict(_))));
        assert_eq!(
            fs::read_to_string(f.root.join("docs/a.txt")).unwrap(),
            "hello world"
        );

        let script = f.root.join("docs/a.txt");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        f.store
            .upload(&p("docs"), &n("a.txt"), true, body(&["replaced"]))
            .await
            .unwrap();
        assert_eq!(fs::read_to_string(&script).unwrap(), "replaced");
        let mode = fs::metadata(&script).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755, "a replaced file keeps its mode");

        let onto_dir = f
            .store
            .upload(&RelativePath::root(), &n("docs"), true, body(&["x"]))
            .await;
        assert!(matches!(onto_dir, Err(DomainError::Conflict(_))));
        assert_eq!(
            names_in(&f.root.join("docs")),
            ["B.txt", "a.txt"],
            "no temp files left"
        );
    }

    #[test]
    fn uploads_publish_the_final_mode_under_the_service_umask() {
        // umask is process-wide. Reuse the filesystem assertions in a child so
        // concurrent tests are unaffected.
        let output = std::process::Command::new("sh")
            .args(["-c", "umask 077 && exec \"$@\"", "sh"])
            .arg(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "files::local_file_store::tests::uploads_are_atomic_and_never_clobber_by_accident",
            ])
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && stdout.contains("1 passed"), "{stdout}");
    }

    #[tokio::test]
    async fn an_in_progress_upload_stays_private() {
        let f = fixture();
        let destination = f.root.join("empty");
        let upload_dir = destination.clone();
        let body = ByteStream::new(stream::once(async move {
            let mut entries = fs::read_dir(upload_dir).unwrap();
            let staging = entries.next().unwrap().unwrap().metadata().unwrap();
            assert!(staging.is_dir());
            assert_eq!(staging.permissions().mode() & 0o077, 0);
            assert!(entries.next().is_none(), "only the staging directory exists");
            Ok(Bytes::from_static(b"complete"))
        }));

        f.store
            .upload(&p("empty"), &n("new.txt"), false, body)
            .await
            .unwrap();
        assert_eq!(names_in(&destination), ["new.txt"]);
    }

    #[tokio::test]
    async fn a_broken_upload_leaves_nothing_behind() {
        let f = fixture();
        let chunks = vec![
            Ok(Bytes::from_static(b"part")),
            Err(std::io::Error::other("client went away")),
        ];
        let result = f
            .store
            .upload(
                &p("empty"),
                &n("big.bin"),
                false,
                ByteStream::new(stream::iter(chunks)),
            )
            .await;
        assert!(result.is_err());
        assert!(names_in(&f.root.join("empty")).is_empty());
    }

    #[tokio::test]
    async fn creates_folders() {
        let f = fixture();
        let entry = f.store.create_dir(&p("docs/new")).await.unwrap();
        assert_eq!((entry.path.as_str(), entry.kind), ("docs/new", EntryKind::Dir));
        assert!(matches!(
            f.store.create_dir(&p("docs/new")).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(matches!(
            f.store.create_dir(&RelativePath::root()).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(matches!(
            f.store.create_dir(&p("x/y")).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn renames_within_the_folder() {
        let f = fixture();
        let entry = f.store.rename(&p("docs/a.txt"), &n("c.txt")).await.unwrap();
        assert_eq!(entry.path.as_str(), "docs/c.txt");
        assert!(f.root.join("docs/c.txt").exists());
        let clash = f.store.rename(&p("docs/c.txt"), &n("B.txt")).await;
        assert!(matches!(clash, Err(DomainError::Conflict(_))));
        assert!(matches!(
            f.store.rename(&p("docs/zz"), &n("q")).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn moves_between_folders() {
        let f = fixture();
        let entry = f.store.move_into(&p("docs/a.txt"), &p("empty")).await.unwrap();
        assert_eq!(entry.path.as_str(), "empty/a.txt");
        assert_eq!(
            fs::read_to_string(f.root.join("empty/a.txt")).unwrap(),
            "hello world"
        );

        fs::write(f.root.join("B.txt"), "clash").unwrap();
        let clash = f.store.move_into(&p("docs/B.txt"), &RelativePath::root()).await;
        assert!(matches!(clash, Err(DomainError::Conflict(_))));

        let into_itself = f.store.move_into(&p("docs"), &p("docs")).await;
        assert!(matches!(into_itself, Err(DomainError::Invalid(_))));
        fs::create_dir(f.root.join("docs/sub")).unwrap();
        let into_child = f.store.move_into(&p("docs"), &p("docs/sub")).await;
        assert!(matches!(into_child, Err(DomainError::Invalid(_))));
        let into_file = f.store.move_into(&p("docs/B.txt"), &p("empty/a.txt")).await;
        assert!(matches!(into_file, Err(DomainError::Invalid(_))));
    }
}
