//! The files feature's use cases, for the whole files root (administrators) or for one
//! member's home folder (`docs/features/member-home.md`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_api::files::{FilesState, HomeFolders, MemberFiles};
use lar_application::files::{
    AppendUpload, CancelUpload, CompressEntries, CopyEntry, CreateDirectory, DeleteFromTrash, DownloadFile,
    ExtractArchive, FindTagged, GetEntryInfo, GetFileIndexStatus, GetSidebar, GetThumbnail, IdentifyFile,
    ListDirectory, ListFolderTags, ListTrash, MoveEntry, RenameEntry, RestoreFromTrash, SaveText,
    SearchFiles, SetFileIndex, SetSidebar, SetTags, StartUpload, TrashEntry, UploadFile, UploadStatus,
};
use lar_application::shared_folders::ListFolderGrants;
use lar_domain::DomainError;
use lar_domain::auth::User;
use lar_domain::files::{RelativePath, SidebarStore, Trash, UploadSessions, home_folder};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::files::{
    ContentIdentifier, FfmpegThumbnailer, HomeTrash, LocalArchiver, LocalCopier, LocalFileSearcher,
    LocalFileStore, LocalTreeMeasurer, PdftoppmThumbnailer, SqliteSidebarStore, XattrTagStore,
};

/// What every view of the files shares: one trash, one set of resumable uploads,
/// one thumbnail cache (keyed by real path, so views never mix them up), and the one
/// file index of the whole files root (members may not reach its routes).
#[derive(Clone)]
pub struct Shared {
    pub db: SqlitePool,
    pub trash: Arc<dyn Trash>,
    pub uploads: Arc<dyn UploadSessions>,
    pub thumbnails: PathBuf,
    pub index_status: GetFileIndexStatus,
    pub set_index: SetFileIndex,
}

/// The use cases over the folder `root`, with this sidebar and trash. `search` is the indexed
/// search of the whole files root; without it (a member's home) searches walk `root`.
pub fn files_state(
    root: &Path,
    sidebar: Arc<dyn SidebarStore>,
    trash: Arc<dyn Trash>,
    shared: &Shared,
    search: Option<SearchFiles>,
) -> Result<FilesState, DomainError> {
    let search = match search {
        Some(search) => search,
        None => SearchFiles::walking(Arc::new(LocalFileSearcher::open(root)?)),
    };
    let store = Arc::new(LocalFileStore::open(root)?);
    let archiver = Arc::new(LocalArchiver::open(root)?);
    let tags = Arc::new(XattrTagStore::open(root)?);
    let uploads = shared.uploads.clone();
    Ok(FilesState {
        list: ListDirectory::new(store.clone()),
        download: DownloadFile::new(store.clone()),
        thumbnail: GetThumbnail::new(
            Arc::new(PdftoppmThumbnailer::open(root, shared.thumbnails.clone())?),
            Arc::new(FfmpegThumbnailer::open(root, shared.thumbnails.clone())?),
        ),
        upload: UploadFile::new(store.clone()),
        save_text: SaveText::new(store.clone()),
        start_upload: StartUpload::new(store.clone(), uploads.clone()),
        upload_status: UploadStatus::new(uploads.clone()),
        append_upload: AppendUpload::new(store.clone(), uploads.clone()),
        cancel_upload: CancelUpload::new(uploads),
        create_dir: CreateDirectory::new(store.clone()),
        rename: RenameEntry::new(store.clone()),
        move_entry: MoveEntry::new(store.clone()),
        copy: CopyEntry::new(store.clone(), Arc::new(LocalCopier::open(root)?)),
        compress: CompressEntries::new(store.clone(), archiver.clone()),
        extract: ExtractArchive::new(store, archiver),
        identify: IdentifyFile::new(Arc::new(ContentIdentifier::open(root)?)),
        search,
        index_status: shared.index_status.clone(),
        set_index: shared.set_index.clone(),
        folder_tags: ListFolderTags::new(tags.clone()),
        set_tags: SetTags::new(tags.clone()),
        find_tagged: FindTagged::new(tags),
        info: GetEntryInfo::new(Arc::new(LocalTreeMeasurer::open(root)?)),
        get_sidebar: GetSidebar::new(sidebar.clone()),
        set_sidebar: SetSidebar::new(sidebar),
        trash: TrashEntry::new(trash.clone()),
        list_trash: ListTrash::new(trash.clone()),
        restore: RestoreFromTrash::new(trash.clone()),
        delete_from_trash: DeleteFromTrash::new(trash),
        homes: None,
    })
}

/// Members' home folders under `<files root>/Users/<username>`, and the folders shared with
/// them, built on first use.
pub struct MemberHomes {
    root: PathBuf,
    shared: Shared,
    grants: ListFolderGrants,
    // Keyed by the folder (relative to the root) and the member, whose sidebar it carries.
    // Std mutex: only held to read or insert, never across an await.
    built: Mutex<HashMap<(String, i64), FilesState>>,
}

impl std::fmt::Debug for MemberHomes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemberHomes")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl MemberHomes {
    pub fn new(root: PathBuf, shared: Shared, grants: ListFolderGrants) -> Self {
        Self {
            root,
            shared,
            grants,
            built: Mutex::default(),
        }
    }

    fn cached(&self, key: &(String, i64)) -> Option<FilesState> {
        self.built.lock().ok()?.get(key).cloned()
    }

    /// The use cases rooted at `folder`, built once per folder and member.
    async fn rooted_at(&self, folder: RelativePath, user: &User) -> Result<FilesState, DomainError> {
        let key = (folder.as_str().to_owned(), user.id);
        if let Some(state) = self.cached(&key) {
            return Ok(state);
        }
        let dir = self.root.join(folder.as_str());
        let sidebar = Arc::new(SqliteSidebarStore::for_member(self.shared.db.clone(), user.id));
        let trash = Arc::new(HomeTrash::new(self.shared.trash.clone(), folder));
        let shared = self.shared.clone();
        // Opening creates the folder and resolves real paths: blocking file-system calls.
        let state = tokio::task::spawn_blocking(move || files_state(&dir, sidebar, trash, &shared, None))
            .await
            .map_err(|e| DomainError::external("home folder", e))??;
        if let Ok(mut built) = self.built.lock() {
            built.insert(key, state.clone());
        }
        Ok(state)
    }
}

#[async_trait]
impl HomeFolders for MemberHomes {
    async fn files_for(&self, user: &User, space: Option<i64>) -> Result<MemberFiles, DomainError> {
        let (folder, writable) = match space {
            None => (home_folder(&user.username)?, true),
            // Looked up on every request, so a folder taken away stops working at once.
            Some(id) => {
                let grant = self.grants.find(user.id, id).await?;
                (grant.path, grant.writable)
            }
        };
        let state = self.rooted_at(folder, user).await?;
        Ok(MemberFiles { state, writable })
    }
}
