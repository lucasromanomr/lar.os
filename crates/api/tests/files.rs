#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use bytes::Bytes;
use futures_util::{StreamExt, stream};
use http_body_util::BodyExt;
use lar_api::files::{self, FilesState};
use lar_application::files::{
    AppendUpload, CancelUpload, CompressEntries, CopyEntry, CreateDirectory, DeleteFromTrash, DownloadFile,
    ExtractArchive, FindTagged, GetEntryInfo, GetFileIndexStatus, GetSidebar, GetThumbnail, IdentifyFile,
    ListDirectory, ListFolderTags, ListTrash, MoveEntry, RenameEntry, RestoreFromTrash, SaveText,
    SearchFiles, SetFileIndex, SetSidebar, SetTags, StartUpload, TrashEntry, UploadFile, UploadStatus,
};
use lar_domain::DomainError;
use lar_domain::auth::{Role, User, Username};
use lar_domain::files::{
    ArchiveKind, Archiver, ByteRange, ByteStream, ContentKind, Download, Entry, EntryKind, FileCopier,
    FileIdentifier, FileIdentity, FileIndexStore, FileName, FileSearcher, FileStore, IndexActivity,
    IndexControl, IndexSettings, MediaThumbnailer, RelativePath, ScannedFolder, SearchQuery, SearchResult,
    SidebarPlaces, SidebarStore, TagColor, TagStore, Tags, ThumbnailSource, Thumbnailer, Trash, TrashItem,
    TreeInfo, TreeMeasurer, UploadId, UploadSession, UploadSessions, UploadTarget,
};
use tower::ServiceExt;

#[path = "files/upload_tags.rs"]
mod upload_tags;

const CONTENT: &str = "hello world";

/// Answers by path: `escape...` is a link out of the root, `missing...` does
/// not exist, `exists...` is taken; anything else works.
struct Fake;

fn entry(path: RelativePath, kind: EntryKind, size_bytes: u64) -> Entry {
    Entry {
        name: path.name().unwrap_or_default().to_owned(),
        path,
        kind,
        size_bytes,
        modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
    }
}

fn check(path: &RelativePath) -> Result<(), DomainError> {
    match path.as_str() {
        p if p.starts_with("escape") => Err(DomainError::Forbidden),
        p if p.starts_with("missing") => Err(DomainError::NotFound(p.to_owned())),
        p if p.ends_with("exists") || p.ends_with("exists.txt") => {
            Err(DomainError::Conflict(format!("{p} already exists")))
        }
        _ => Ok(()),
    }
}

#[async_trait]
impl FileStore for Fake {
    async fn list(&self, dir: &RelativePath) -> Result<Vec<Entry>, DomainError> {
        check(dir)?;
        let child = |n: &str| dir.child(&FileName::parse(n).unwrap());
        Ok(vec![
            entry(child("b.txt"), EntryKind::File, 3),
            entry(child("Photos"), EntryKind::Dir, 4096),
            entry(child("a.txt"), EntryKind::File, 11),
        ])
    }

    async fn download(&self, path: &RelativePath, range: Option<ByteRange>) -> Result<Download, DomainError> {
        check(path)?;
        let entry = entry(path.clone(), EntryKind::File, CONTENT.len() as u64);
        let body = |s: &'static str| ByteStream::new(stream::iter([Ok(Bytes::from_static(s.as_bytes()))]));
        Ok(match range {
            None => Download::Full {
                entry,
                body: body(CONTENT),
            },
            Some(r) => match r.resolve(entry.size_bytes) {
                None => Download::RangeNotSatisfiable {
                    size: entry.size_bytes,
                },
                Some((first, last)) => {
                    let part = &CONTENT[first as usize..=last as usize];
                    Download::Partial {
                        entry,
                        first,
                        last,
                        body: body(part),
                    }
                }
            },
        })
    }

    async fn upload(
        &self,
        dir: &RelativePath,
        name: &FileName,
        overwrite: bool,
        body: ByteStream,
    ) -> Result<Entry, DomainError> {
        let path = dir.child(name);
        if !overwrite {
            check(&path)?;
        }
        let size: usize = body
            .map(|c| c.unwrap().len())
            .collect::<Vec<_>>()
            .await
            .iter()
            .sum();
        Ok(entry(path, EntryKind::File, size as u64))
    }

    async fn create_dir(&self, path: &RelativePath) -> Result<Entry, DomainError> {
        check(path)?;
        Ok(entry(path.clone(), EntryKind::Dir, 0))
    }

    async fn rename(&self, path: &RelativePath, new_name: &FileName) -> Result<Entry, DomainError> {
        check(path)?;
        Ok(entry(path.parent().unwrap().child(new_name), EntryKind::File, 1))
    }

    async fn move_into(&self, from: &RelativePath, to_dir: &RelativePath) -> Result<Entry, DomainError> {
        check(from)?;
        check(to_dir)?;
        let name = FileName::parse(from.name().unwrap()).unwrap();
        Ok(entry(to_dir.child(&name), EntryKind::File, 1))
    }
}

#[async_trait]
impl Trash for Fake {
    async fn put(&self, path: &RelativePath) -> Result<TrashItem, DomainError> {
        check(path)?;
        Ok(item(path.clone()))
    }

    async fn list(&self) -> Result<Vec<TrashItem>, DomainError> {
        Ok(vec![item(RelativePath::parse("docs/old.txt").unwrap())])
    }

    async fn restore(&self, id: i64) -> Result<Entry, DomainError> {
        match id {
            7 => Ok(entry(
                RelativePath::parse("docs/old.txt").unwrap(),
                EntryKind::File,
                5,
            )),
            8 => Err(DomainError::Conflict("docs/old.txt already exists".into())),
            _ => Err(DomainError::NotFound(format!("trash item {id}"))),
        }
    }

    async fn purge(&self, id: i64) -> Result<(), DomainError> {
        if id == 7 {
            Ok(())
        } else {
            Err(DomainError::NotFound(format!("trash item {id}")))
        }
    }
}

fn item(path: RelativePath) -> TrashItem {
    TrashItem {
        id: 7,
        name: path.name().unwrap_or_default().to_owned(),
        original_path: path,
        kind: EntryKind::File,
        size_bytes: 5,
        trashed_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
    }
}

#[async_trait]
impl Thumbnailer for Fake {
    async fn pdf_first_page(&self, path: &RelativePath) -> Result<Vec<u8>, DomainError> {
        match path.as_str() {
            p if p.starts_with("missing") => Err(DomainError::NotFound(p.to_owned())),
            p if p.starts_with("broken") => Err(DomainError::Invalid("the PDF could not be drawn".into())),
            _ => Ok(b"\x89PNG".to_vec()),
        }
    }
}

#[async_trait]
impl MediaThumbnailer for Fake {
    async fn frame(&self, path: &RelativePath, _: ThumbnailSource) -> Result<Vec<u8>, DomainError> {
        check(path)?;
        Ok(b"\xff\xd8\xff".to_vec())
    }
}

#[async_trait]
impl FileCopier for Fake {
    async fn copy(&self, from: &RelativePath, to: &RelativePath) -> Result<Entry, DomainError> {
        check(from)?;
        check(to)?;
        Ok(entry(to.clone(), EntryKind::File, 11))
    }
}

#[async_trait]
impl lar_domain::files::FolderBindings for Fake {
    async fn mounted_by(&self, path: &RelativePath) -> Result<Vec<String>, DomainError> {
        Ok(if path.as_str() == "music" {
            vec!["Player".to_owned()]
        } else {
            vec![]
        })
    }
}

#[async_trait]
impl TreeMeasurer for Fake {
    async fn measure(&self, path: &RelativePath) -> Result<TreeInfo, DomainError> {
        check(path)?;
        Ok(TreeInfo {
            files: 3,
            folders: 1,
            bytes: 5_000_000_000,
            truncated: false,
        })
    }
}

#[async_trait]
impl Archiver for Fake {
    async fn compress(&self, items: &[RelativePath], to: &RelativePath) -> Result<Entry, DomainError> {
        items.iter().try_for_each(check)?;
        Ok(entry(to.clone(), EntryKind::File, 42))
    }
    async fn extract(
        &self,
        archive: &RelativePath,
        _: ArchiveKind,
        to: &RelativePath,
    ) -> Result<Entry, DomainError> {
        check(archive)?;
        Ok(entry(to.clone(), EntryKind::Dir, 0))
    }
}

#[async_trait]
impl FileIdentifier for Fake {
    async fn identify(&self, path: &RelativePath) -> Result<FileIdentity, DomainError> {
        check(path)?;
        Ok(FileIdentity {
            kind: ContentKind::Image,
            mime: "image/png".into(),
            extension: Some("png".into()),
        })
    }
}

#[async_trait]
impl FileSearcher for Fake {
    async fn search(&self, query: &SearchQuery) -> Result<SearchResult, DomainError> {
        check(&query.dir)?;
        let found = entry(
            RelativePath::parse("docs/Relatorio.pdf").unwrap(),
            EntryKind::File,
            3,
        );
        Ok(SearchResult {
            entries: if query.matches_name(&found.name) {
                vec![found]
            } else {
                vec![]
            },
            truncated: false,
        })
    }
}

#[async_trait]
impl TagStore for Fake {
    async fn tags_in(&self, dir: &RelativePath) -> Result<Vec<(String, Tags)>, DomainError> {
        check(dir)?;
        Ok(vec![("a.txt".into(), Tags::new([TagColor::Red]))])
    }
    async fn set(&self, path: &RelativePath, _: &Tags) -> Result<(), DomainError> {
        check(path)
    }
    async fn tagged(&self, dir: &RelativePath, _: TagColor) -> Result<SearchResult, DomainError> {
        check(dir)?;
        Ok(SearchResult {
            entries: vec![entry(
                RelativePath::parse("docs/a.txt").unwrap(),
                EntryKind::File,
                1,
            )],
            truncated: false,
        })
    }
}

const UPLOAD_ID: &str = "0123456789abcdef0123456789abcdef";

/// One upload, always half done: 2 of 4 bytes of `docs/big.bin`. Each request builds a new app,
/// so it cannot remember parts; the routes only need to see both answers.
#[async_trait]
impl UploadSessions for Fake {
    async fn create(&self, target: UploadTarget) -> Result<UploadSession, DomainError> {
        Ok(UploadSession {
            id: UploadId::parse(UPLOAD_ID)?,
            target,
            received: 0,
        })
    }
    async fn get(&self, id: &UploadId) -> Result<UploadSession, DomainError> {
        if id.as_str() != UPLOAD_ID {
            return Err(DomainError::NotFound("upload".into()));
        }
        let target = UploadTarget {
            dir: RelativePath::parse("docs")?,
            name: FileName::parse("big.bin")?,
            size: 4,
            overwrite: false,
        };
        Ok(UploadSession {
            id: id.clone(),
            target,
            received: 2,
        })
    }
    async fn append(
        &self,
        id: &UploadId,
        offset: u64,
        body: ByteStream,
    ) -> Result<UploadSession, DomainError> {
        let mut session = UploadSessions::get(self, id).await?;
        if offset != session.received {
            return Err(DomainError::conflict("upload_offset", "wrong offset"));
        }
        let bytes: Vec<_> = body.collect().await;
        session.received += bytes
            .iter()
            .map(|c| c.as_ref().map_or(0, |b| b.len() as u64))
            .sum::<u64>();
        Ok(session)
    }
    async fn read(&self, _: &UploadId) -> Result<ByteStream, DomainError> {
        Ok(ByteStream::new(stream::iter([Ok(Bytes::from_static(b"abcd"))])))
    }
    async fn remove(&self, _: &UploadId) -> Result<(), DomainError> {
        Ok(())
    }
}

/// Never saved: every request builds a new app, so `GET` always sees the defaults.
#[async_trait]
impl SidebarStore for Fake {
    async fn load(&self) -> Result<Option<SidebarPlaces>, DomainError> {
        Ok(None)
    }
    async fn save(&self, _: &SidebarPlaces) -> Result<(), DomainError> {
        Ok(())
    }
}

/// An index that is on but never finished a pass, so searches walk (the `Fake` searcher).
#[async_trait]
impl FileIndexStore for Fake {
    async fn settings(&self) -> Result<IndexSettings, DomainError> {
        Ok(IndexSettings {
            enabled: true,
            ready: false,
            last_pass: None,
            last_full_pass: None,
        })
    }
    async fn set_enabled(&self, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
    async fn folder_stamp(&self, _: &RelativePath) -> Result<Option<i64>, DomainError> {
        Ok(None)
    }
    async fn child_folders(&self, _: &RelativePath) -> Result<Vec<RelativePath>, DomainError> {
        Ok(Vec::new())
    }
    async fn replace_folder(&self, _: &RelativePath, _: &ScannedFolder) -> Result<(), DomainError> {
        Ok(())
    }
    async fn remove_folder(&self, _: &RelativePath) -> Result<(), DomainError> {
        Ok(())
    }
    async fn finish_pass(&self, _: SystemTime, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
    async fn count(&self) -> Result<u64, DomainError> {
        Ok(42)
    }
    async fn search(&self, _: &SearchQuery) -> Result<SearchResult, DomainError> {
        Err(DomainError::Invalid("the index is not ready".into()))
    }
}

impl IndexControl for Fake {
    fn request_pass(&self) {}
    fn activity(&self) -> IndexActivity {
        IndexActivity::Scanning
    }
}

fn state() -> FilesState {
    let store = Arc::new(Fake);
    FilesState {
        list: ListDirectory::new(store.clone()),
        download: DownloadFile::new(store.clone()),
        thumbnail: GetThumbnail::new(store.clone(), store.clone()),
        upload: UploadFile::new(store.clone()),
        save_text: SaveText::new(store.clone()),
        start_upload: StartUpload::new(store.clone(), store.clone()),
        upload_status: UploadStatus::new(store.clone()),
        append_upload: AppendUpload::new(store.clone(), store.clone()),
        cancel_upload: CancelUpload::new(store.clone()),
        create_dir: CreateDirectory::new(store.clone()),
        rename: RenameEntry::new(store.clone()).with_bindings(store.clone()),
        move_entry: MoveEntry::new(store.clone()).with_bindings(store.clone()),
        copy: CopyEntry::new(store.clone(), store.clone()),
        compress: CompressEntries::new(store.clone(), store.clone()),
        extract: ExtractArchive::new(store.clone(), store.clone()),
        info: GetEntryInfo::new(store.clone()).with_bindings(store.clone()),
        identify: IdentifyFile::new(store.clone()),
        search: SearchFiles::new(store.clone(), store.clone(), store.clone()),
        index_status: GetFileIndexStatus::new(store.clone(), store.clone()),
        set_index: SetFileIndex::new(store.clone(), store.clone()),
        folder_tags: ListFolderTags::new(store.clone()),
        set_tags: SetTags::new(store.clone()),
        upload_tags: lar_application::files::ManageUploadTags::new(store.clone()),
        find_tagged: FindTagged::new(store.clone()),
        get_sidebar: GetSidebar::new(store.clone()),
        set_sidebar: SetSidebar::new(store.clone()),
        trash: TrashEntry::new(store.clone()).with_bindings(store.clone()),
        list_trash: ListTrash::new(store.clone()),
        restore: RestoreFromTrash::new(store.clone()),
        delete_from_trash: DeleteFromTrash::new(store),
        homes: None,
    }
}

fn app() -> axum::Router {
    axum::Router::new().nest("/api/v1/files", files::routes(state()))
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: Bytes,
}

impl Reply {
    fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or(serde_json::Value::Null)
    }

    fn header(&self, name: header::HeaderName) -> &str {
        self.headers.get(name).map_or("", |v| v.to_str().unwrap())
    }

    fn code(&self) -> String {
        self.json()["code"].as_str().unwrap_or_default().to_owned()
    }
}

async fn send(req: Request<Body>) -> Reply {
    let res = app().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        headers,
        body,
    }
}

async fn get(uri: &str) -> Reply {
    send(Request::get(uri).body(Body::empty()).unwrap()).await
}

async fn get_range(uri: &str, range: &str) -> Reply {
    send(
        Request::get(uri)
            .header(header::RANGE, range)
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

async fn post_json(uri: &str, json: serde_json::Value) -> Reply {
    let req = Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json.to_string()))
        .unwrap();
    send(req).await
}

async fn post_bytes(uri: &str, body: Vec<u8>) -> Reply {
    send(Request::post(uri).body(Body::from(body)).unwrap()).await
}

#[tokio::test]
async fn list_returns_folders_first_in_camel_case() {
    let r = get("/api/v1/files/list?path=docs").await;
    assert_eq!(r.status, StatusCode::OK);
    let json = r.json();
    assert_eq!(json["path"], "docs");
    let names: Vec<_> = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].clone())
        .collect();
    assert_eq!(names, ["Photos", "a.txt", "b.txt"]);
    let a = &json["entries"][1];
    assert_eq!(a["path"], "docs/a.txt");
    assert_eq!(a["kind"], "file");
    assert_eq!(a["sizeBytes"], 11);
    assert_eq!(a["modified"], "2023-11-14T22:13:20Z");
    assert_eq!(json["entries"][0]["kind"], "dir");
}

#[tokio::test]
async fn list_defaults_to_the_root() {
    let r = get("/api/v1/files/list").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["path"], "");
    assert_eq!(r.json()["entries"][1]["path"], "a.txt");
}

#[tokio::test]
async fn traversal_attempts_are_rejected() {
    for uri in [
        "/api/v1/files/list?path=..",
        "/api/v1/files/list?path=../etc",
        "/api/v1/files/list?path=docs/../../etc",
        "/api/v1/files/list?path=%2Fetc",
        "/api/v1/files/list?path=a%00b",
        "/api/v1/files/list?path=a//b",
        "/api/v1/files/download?path=../../etc/shadow",
        "/api/v1/files/download?path=/etc/shadow",
    ] {
        let r = get(uri).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(r.code(), "invalid", "{uri}");
    }
    let r = get("/api/v1/files/list?path=escape").await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (StatusCode::FORBIDDEN, "forbidden")
    );
    let r = get("/api/v1/files/download?path=escape/secret").await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (StatusCode::FORBIDDEN, "forbidden")
    );
    let r = get("/api/v1/files/list?path=missing").await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (StatusCode::NOT_FOUND, "not_found")
    );
}

#[tokio::test]
async fn download_streams_the_whole_file() {
    let r = get("/api/v1/files/download?path=docs/relat%C3%B3rio.txt").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body, CONTENT);
    assert_eq!(r.header(header::CONTENT_TYPE), "text/plain");
    assert_eq!(r.header(header::CONTENT_LENGTH), "11");
    assert_eq!(r.header(header::ACCEPT_RANGES), "bytes");
    assert_eq!(
        r.header(header::CONTENT_DISPOSITION),
        "attachment; filename=\"relat_rio.txt\"; filename*=UTF-8''relat%C3%B3rio.txt"
    );
    assert_eq!(r.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
    assert_eq!(r.header(header::CONTENT_SECURITY_POLICY), "sandbox");

    let r = get("/api/v1/files/download?path=movie.mp4&inline=1").await;
    assert_eq!(r.header(header::CONTENT_TYPE), "video/mp4");
    assert!(r.header(header::CONTENT_DISPOSITION).starts_with("inline; "));
    let r = get("/api/v1/files/download?path=blob.unknownext").await;
    assert_eq!(r.header(header::CONTENT_TYPE), "application/octet-stream");
}

#[tokio::test]
async fn download_serves_single_ranges() {
    let uri = "/api/v1/files/download?path=a.txt";
    let r = get_range(uri, "bytes=0-4").await;
    assert_eq!(r.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(r.body, "hello");
    assert_eq!(r.header(header::CONTENT_RANGE), "bytes 0-4/11");
    assert_eq!(r.header(header::CONTENT_LENGTH), "5");

    let r = get_range(uri, "bytes=-5").await;
    assert_eq!(
        (r.status, &r.body[..]),
        (StatusCode::PARTIAL_CONTENT, &b"world"[..])
    );
    assert_eq!(r.header(header::CONTENT_RANGE), "bytes 6-10/11");

    let r = get_range(uri, "bytes=6-999").await;
    assert_eq!(r.header(header::CONTENT_RANGE), "bytes 6-10/11");

    let r = get_range(uri, "bytes=11-").await;
    assert_eq!(r.status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(r.header(header::CONTENT_RANGE), "bytes */11");

    // Several ranges or nonsense: the whole file.
    for range in ["bytes=0-1,3-4", "bytes=x-y", "lines=1-2"] {
        let r = get_range(uri, range).await;
        assert_eq!(
            (r.status, &r.body[..]),
            (StatusCode::OK, CONTENT.as_bytes()),
            "{range}"
        );
    }
}

#[tokio::test]
async fn upload_creates_and_refuses_to_clobber() {
    let r = post_bytes("/api/v1/files/upload?dir=docs&name=new.txt", b"abc".to_vec()).await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.json()["path"], "docs/new.txt");
    assert_eq!(r.json()["sizeBytes"], 3);

    let r = post_bytes("/api/v1/files/upload?dir=docs&name=exists.txt", b"abc".to_vec()).await;
    assert_eq!((r.status, r.code().as_str()), (StatusCode::CONFLICT, "conflict"));
    let r = post_bytes(
        "/api/v1/files/upload?dir=docs&name=exists.txt&overwrite=1",
        b"abc".to_vec(),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);

    let r = post_bytes("/api/v1/files/upload?name=root.txt", b"x".to_vec()).await;
    assert_eq!(r.json()["path"], "root.txt");
}

#[tokio::test]
async fn upload_has_no_body_limit() {
    let big = vec![7u8; 5 * 1024 * 1024];
    let r = post_bytes("/api/v1/files/upload?dir=&name=big.bin", big).await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.json()["sizeBytes"], 5 * 1024 * 1024);
}

#[tokio::test]
async fn upload_rejects_bad_names_and_dirs() {
    for uri in [
        "/api/v1/files/upload?dir=docs&name=a%2Fb",
        "/api/v1/files/upload?dir=docs&name=..",
        "/api/v1/files/upload?dir=docs&name=",
        "/api/v1/files/upload?dir=..&name=x",
    ] {
        let r = post_bytes(uri, b"x".to_vec()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{uri}");
    }
    let r = post_bytes("/api/v1/files/upload?dir=escape&name=x", b"x".to_vec()).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn mkdir_creates_folders() {
    let r = post_json("/api/v1/files/mkdir", serde_json::json!({ "path": "docs/new" })).await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.json()["kind"], "dir");
    let r = post_json(
        "/api/v1/files/mkdir",
        serde_json::json!({ "path": "docs/exists" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = post_json("/api/v1/files/mkdir", serde_json::json!({ "path": "../x" })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn rename_takes_a_single_name() {
    let r = post_json(
        "/api/v1/files/rename",
        serde_json::json!({ "path": "docs/a.txt", "newName": "b.txt" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["path"], "docs/b.txt");
    for body in [
        serde_json::json!({ "path": "docs/a.txt", "newName": "x/y" }),
        serde_json::json!({ "path": "docs/a.txt", "newName": ".." }),
        serde_json::json!({ "path": "", "newName": "root" }),
    ] {
        let r = post_json("/api/v1/files/rename", body.clone()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}");
    }
}

#[tokio::test]
async fn move_keeps_the_name() {
    let r = post_json(
        "/api/v1/files/move",
        serde_json::json!({ "from": "docs/a.txt", "toDir": "archive" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["path"], "archive/a.txt");
    let r = post_json(
        "/api/v1/files/move",
        serde_json::json!({ "from": "", "toDir": "archive" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = post_json(
        "/api/v1/files/move",
        serde_json::json!({ "from": "a", "toDir": "escape" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = post_json(
        "/api/v1/files/move",
        serde_json::json!({ "from": "a", "toDir": "dir/exists" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn copy_picks_a_free_name() {
    let copy = |from: &str, to_dir: &str| {
        post_json(
            "/api/v1/files/copy",
            serde_json::json!({ "from": from, "toDir": to_dir }),
        )
    };
    let r = copy("docs/a.txt", "docs").await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.json()["path"], "docs/a copy.txt");
    let r = copy("docs/Photos", "archive").await;
    assert_eq!(r.json()["path"], "archive/Photos copy");
    assert_eq!(copy("docs/c.txt", "archive").await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        copy("docs/Photos", "docs/Photos/x").await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(copy("../a", "docs").await.status, StatusCode::BAD_REQUEST);
    assert_eq!(copy("docs/a.txt", "escape").await.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn compress_and_extract_name_their_results() {
    let r = post_json(
        "/api/v1/files/compress",
        serde_json::json!({ "paths": ["docs/a.txt", "docs/b.txt"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.json()["path"], "docs/Archive.zip");
    let r = post_json(
        "/api/v1/files/compress",
        serde_json::json!({ "paths": ["docs/a.txt", "x/b.txt"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = post_json(
        "/api/v1/files/compress",
        serde_json::json!({ "paths": ["escape/a"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let r = post_json(
        "/api/v1/files/extract",
        serde_json::json!({ "path": "docs/Photos.tar.gz" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.json()["path"], "docs/Photos copy");
    let r = post_json(
        "/api/v1/files/extract",
        serde_json::json!({ "path": "docs/a.txt" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn info_reports_large_sizes_as_numbers() {
    let r = get("/api/v1/files/info?path=docs").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.json(),
        serde_json::json!({ "files": 3, "folders": 1, "bytes": 5_000_000_000_u64, "truncated": false })
    );
    assert_eq!(
        get("/api/v1/files/info?path=missing").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn sidebar_defaults_to_null_and_validates_puts() {
    assert_eq!(
        get("/api/v1/files/sidebar").await.json(),
        serde_json::json!({ "places": null })
    );
    let put = |places: serde_json::Value| {
        let req = Request::put("/api/v1/files/sidebar")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::json!({ "places": places }).to_string()))
            .unwrap();
        send(req)
    };
    let r = put(serde_json::json!(["Media", ""])).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json(), serde_json::json!({ "places": ["Media", ""] }));
    assert_eq!(
        put(serde_json::json!(["Media", "Media"])).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        put(serde_json::json!(["../etc"])).await.status,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn trash_round_trip() {
    let r = post_json(
        "/api/v1/files/trash",
        serde_json::json!({ "path": "docs/old.txt" }),
    )
    .await;
    assert_eq!(
        (r.status, r.json()),
        (StatusCode::OK, serde_json::json!({ "id": 7 }))
    );
    let r = post_json("/api/v1/files/trash", serde_json::json!({ "path": "" })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    let r = get("/api/v1/files/trash").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.json(),
        serde_json::json!([{
            "id": 7,
            "originalPath": "docs/old.txt",
            "name": "old.txt",
            "kind": "file",
            "sizeBytes": 5,
            "trashedAt": "2023-11-14T22:13:20Z",
        }])
    );

    let r = send(
        Request::post("/api/v1/files/trash/7/restore")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(
        (r.status, r.json()["path"].clone()),
        (StatusCode::OK, "docs/old.txt".into())
    );
    let r = send(
        Request::post("/api/v1/files/trash/8/restore")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = send(
        Request::post("/api/v1/files/trash/9/restore")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    let r = send(
        Request::delete("/api/v1/files/trash/7")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = send(
        Request::delete("/api/v1/files/trash/9")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = send(
        Request::delete("/api/v1/files/trash/abc")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn thumbnails_are_png_for_pdfs_and_jpeg_for_media() {
    let r = get("/api/v1/files/thumbnail?path=docs/Invoice.pdf").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.header(header::CONTENT_TYPE), "image/png");
    assert_eq!(r.header(header::CACHE_CONTROL), "private, max-age=86400");
    assert_eq!(&r.body[..], b"\x89PNG");

    let r = get("/api/v1/files/thumbnail?path=docs/trip.MOV").await;
    assert_eq!(r.header(header::CONTENT_TYPE), "image/jpeg");
    assert_eq!(
        get("/api/v1/files/thumbnail?path=escape/a.jpg").await.status,
        StatusCode::FORBIDDEN
    );

    let r = get("/api/v1/files/thumbnail?path=docs/a.txt").await;
    assert_eq!(
        (r.status, r.code().as_str()),
        (StatusCode::BAD_REQUEST, "invalid")
    );
    let r = get("/api/v1/files/thumbnail?path=broken.pdf").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = get("/api/v1/files/thumbnail?path=missing.pdf").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = get("/api/v1/files/thumbnail?path=../etc/x.pdf").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn identify_tells_the_content_type() {
    let r = get("/api/v1/files/identify?path=docs/scan").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["kind"], "image");
    assert_eq!(r.json()["extension"], "png");
    assert_eq!(
        get("/api/v1/files/identify?path=").await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        get("/api/v1/files/identify?path=../x").await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        get("/api/v1/files/identify?path=missing").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn search_finds_by_name_and_checks_the_filters() {
    let r = get("/api/v1/files/search?path=docs&q=relat%C3%B3rio").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["entries"][0]["path"], "docs/Relatorio.pdf");
    assert_eq!(r.json()["truncated"], false);
    for bad in ["q=a", "q=ab&kind=planet", "q=ab&path=../x", "q=ab&minBytes=-1"] {
        assert_eq!(
            get(&format!("/api/v1/files/search?{bad}")).await.status,
            StatusCode::BAD_REQUEST,
            "{bad}"
        );
    }
    assert_eq!(
        get("/api/v1/files/search?path=missing&q=ab").await.status,
        StatusCode::NOT_FOUND
    );
}

async fn put_json(uri: &str, json: serde_json::Value) -> Reply {
    let req = Request::put(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json.to_string()))
        .unwrap();
    send(req).await
}

#[tokio::test]
async fn tags_are_read_set_and_found() {
    let r = get("/api/v1/files/tags?path=docs").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["items"][0]["tags"][0], "red");
    let ok = put_json(
        "/api/v1/files/tags",
        serde_json::json!({ "path": "docs/a.txt", "tags": ["blue", "red"] }),
    )
    .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    let bad = put_json(
        "/api/v1/files/tags",
        serde_json::json!({ "path": "docs/a.txt", "tags": ["pink"] }),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let root = put_json(
        "/api/v1/files/tags",
        serde_json::json!({ "path": "", "tags": [] }),
    )
    .await;
    assert_eq!(root.status, StatusCode::BAD_REQUEST);
    let found = get("/api/v1/files/tagged?path=&color=red").await;
    assert_eq!(found.json()["entries"][0]["path"], "docs/a.txt");
    assert_eq!(
        get("/api/v1/files/tagged?color=pink").await.status,
        StatusCode::BAD_REQUEST
    );
}

async fn send_body(method: &str, uri: &str, body: &'static str) -> Reply {
    send(
        Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::from(body))
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn resumable_uploads_start_resume_and_finish() {
    let req = Request::post("/api/v1/files/uploads")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"dir":"docs","name":"big.bin","size":4}"#))
        .unwrap();
    let started = send(req).await;
    assert_eq!(started.status, StatusCode::CREATED);
    assert_eq!(
        (started.json()["id"].as_str(), started.json()["received"].as_u64()),
        (Some(UPLOAD_ID), Some(0))
    );

    let taken = Request::post("/api/v1/files/uploads")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"dir":"docs","name":"a.txt","size":4}"#))
        .unwrap();
    assert_eq!(send(taken).await.status, StatusCode::CONFLICT);

    let status = get(&format!("/api/v1/files/uploads/{UPLOAD_ID}")).await;
    assert_eq!(
        (status.json()["received"].as_u64(), status.json()["size"].as_u64()),
        (Some(2), Some(4))
    );
    assert_eq!(
        get("/api/v1/files/uploads/..%2Fetc").await.status,
        StatusCode::NOT_FOUND
    );

    let wrong = send_body(
        "PATCH",
        &format!("/api/v1/files/uploads/{UPLOAD_ID}?offset=0"),
        "ab",
    )
    .await;
    assert_eq!(
        (wrong.status, wrong.code()),
        (StatusCode::CONFLICT, "upload_offset".to_owned())
    );
    let done = send_body(
        "PATCH",
        &format!("/api/v1/files/uploads/{UPLOAD_ID}?offset=2"),
        "cd",
    )
    .await;
    assert_eq!(done.status, StatusCode::OK);
    assert_eq!(done.json()["entry"]["path"], "docs/big.bin");

    let cancelled = send_body("DELETE", &format!("/api/v1/files/uploads/{UPLOAD_ID}"), "").await;
    assert_eq!(cancelled.status, StatusCode::NO_CONTENT);
}

/// Counts the members whose home was asked for.
#[derive(Debug, Default)]
struct Homes(std::sync::atomic::AtomicUsize);

#[async_trait]
impl files::HomeFolders for Homes {
    /// Space 7 is a read-only shared folder; any other space is not shared with Ana.
    async fn files_for(&self, user: &User, space: Option<i64>) -> Result<files::MemberFiles, DomainError> {
        assert_eq!(user.username.as_str(), "ana");
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        match space {
            None | Some(7) => Ok(files::MemberFiles {
                state: state(),
                writable: space.is_none(),
            }),
            Some(other) => Err(DomainError::NotFound(format!("shared folder {other}"))),
        }
    }
}

#[tokio::test]
async fn members_get_their_home_and_administrators_the_root() {
    let homes = Arc::new(Homes::default());
    let mut with_homes = state();
    with_homes.homes = Some(homes.clone());
    let app = axum::Router::new().nest("/api/v1/files", files::routes(with_homes));
    let list = |user: Option<User>| {
        let mut req = Request::get("/api/v1/files/list").body(Body::empty()).unwrap();
        if let Some(user) = user {
            req.extensions_mut().insert(user);
        }
        app.clone().oneshot(req)
    };
    let user = |role| User {
        id: 2,
        username: Username::parse("ana").unwrap(),
        role,
    };

    assert_eq!(
        list(Some(user(Role::Admin))).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(homes.0.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(
        list(Some(user(Role::Member))).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(homes.0.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(list(None).await.unwrap().status(), StatusCode::UNAUTHORIZED);
}

async fn put_text(uri: &str, body: &'static str) -> Reply {
    send(Request::put(uri).body(Body::from(body)).unwrap()).await
}

#[tokio::test]
async fn text_saves_only_over_the_version_the_editor_opened() {
    let opened = "2023-11-14T22:13:20Z";
    let r = put_text(
        &format!("/api/v1/files/text?path=docs/a.txt&expected={opened}"),
        "hello",
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["path"], "docs/a.txt");

    let r = put_text(
        "/api/v1/files/text?path=docs/a.txt&expected=2023-11-14T22:20:00Z",
        "x",
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.code(), "changed_elsewhere");

    let r = put_text("/api/v1/files/text?path=docs/a.txt&overwrite=1", "mine").await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn downloads_say_when_the_file_was_modified() {
    let r = get("/api/v1/files/download?path=docs/a.txt&inline=1").await;
    assert_eq!(
        r.header(header::HeaderName::from_static("x-lar-modified")),
        "2023-11-14T22:13:20Z"
    );
}

#[tokio::test]
async fn text_refuses_bad_times_paths_and_existing_files_without_a_time() {
    let r = put_text("/api/v1/files/text?path=docs/a.txt&expected=yesterday", "x").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = put_text("/api/v1/files/text?path=../a.txt", "x").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = put_text("/api/v1/files/text?path=docs/exists.txt", "x").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn index_reports_its_state_and_takes_the_switch() {
    let r = get("/api/v1/files/index").await;
    assert_eq!(r.status, StatusCode::OK);
    let body = r.json();
    assert_eq!(body["enabled"], true);
    assert_eq!(body["ready"], false);
    assert_eq!(body["activity"], "scanning");
    assert_eq!(body["items"], 42);
    assert!(body["lastPass"].is_null());
    let put = put_json("/api/v1/files/index", serde_json::json!({ "enabled": false })).await;
    assert_eq!(put.status, StatusCode::OK);
    let refresh = post_json("/api/v1/files/index/refresh", serde_json::json!({})).await;
    assert_eq!(refresh.status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn shared_folders_answer_by_space_and_stay_read_only_when_asked() {
    let mut with_homes = state();
    with_homes.homes = Some(Arc::new(Homes::default()));
    let app = axum::Router::new().nest("/api/v1/files", files::routes(with_homes));
    let send = |method: &str, uri: &str| {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"path":"new"}"#))
            .unwrap();
        req.extensions_mut().insert(User {
            id: 2,
            username: Username::parse("ana").unwrap(),
            role: Role::Member,
        });
        let app = app.clone();
        async move { app.oneshot(req).await.unwrap().status() }
    };
    assert_eq!(send("GET", "/api/v1/files/list?space=7").await, StatusCode::OK);
    assert_eq!(
        send("POST", "/api/v1/files/mkdir?space=7").await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(send("POST", "/api/v1/files/mkdir").await, StatusCode::CREATED);
    assert_eq!(
        send("GET", "/api/v1/files/list?space=9").await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send("GET", "/api/v1/files/list?space=x").await,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn library_info_and_relocation_conflicts() {
    let r = get("/api/v1/files/info?path=music").await;
    assert_eq!(r.json()["mountedBy"], serde_json::json!(["Player"]));
    for (action, body) in [
        ("rename", serde_json::json!({"path":"music", "newName":"old"})),
        ("move", serde_json::json!({"from":"music", "toDir":"elsewhere"})),
        ("trash", serde_json::json!({"path":"music"})),
    ] {
        let r = post_json(&format!("/api/v1/files/{action}"), body).await;
        assert_eq!(r.status, StatusCode::CONFLICT);
        assert_eq!(r.code(), "folder_in_use_by_app");
        assert!(!r.json().to_string().contains("Player"));
    }
}
