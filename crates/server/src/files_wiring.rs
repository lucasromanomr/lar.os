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
use lar_domain::files::{RelativePath, SidebarStore, Trash, UploadTagScope, home_folder};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::apps::{LocalAppFiles, SqliteAppRepository};
use lar_infrastructure::files::{
    ContentIdentifier, FfmpegThumbnailer, HomeTrash, LocalArchiver, LocalCopier, LocalFileSearcher,
    LocalFileStore, LocalFolderBindings, LocalTreeMeasurer, LocalUploadSessions, PdftoppmThumbnailer,
    SqliteSidebarStore, XattrTagStore,
};

/// What every view of the files shares: one trash, one set of resumable uploads,
/// one thumbnail cache (keyed by real path, so views never mix them up), and the one
/// file index of the whole files root (members may not reach its routes).
#[derive(Clone)]
pub struct Shared {
    pub db: SqlitePool,
    pub apps_dir: PathBuf,
    pub files_root: PathBuf,
    pub trash: Arc<dyn Trash>,
    pub uploads: Arc<LocalUploadSessions>,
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
    files_for_view(root, sidebar, trash, shared, search, Some(UploadTagScope::Owner))
}

fn files_for_view(
    root: &Path,
    sidebar: Arc<dyn SidebarStore>,
    trash: Arc<dyn Trash>,
    shared: &Shared,
    search: Option<SearchFiles>,
    scope: Option<UploadTagScope>,
) -> Result<FilesState, DomainError> {
    let bindings = Arc::new(LocalFolderBindings::open(
        root,
        &shared.files_root,
        Arc::new(SqliteAppRepository::new(shared.db.clone())),
        Arc::new(LocalAppFiles::new(&shared.apps_dir, &shared.files_root)?),
    )?);
    let info = GetEntryInfo::new(Arc::new(LocalTreeMeasurer::open(root)?));
    let info = if root == shared.files_root {
        info.with_bindings(bindings.clone())
    } else {
        info
    };
    let search = match search {
        Some(search) => search,
        None => SearchFiles::walking(Arc::new(LocalFileSearcher::open(root)?)),
    };
    let store = Arc::new(LocalFileStore::open(root)?);
    let archiver = Arc::new(LocalArchiver::open(root)?);
    let tags = Arc::new(XattrTagStore::open(root)?);
    let uploads = shared.uploads.clone();
    let incoming = Arc::new(store.for_uploads(scope));
    Ok(FilesState {
        list: ListDirectory::new(store.clone()),
        download: DownloadFile::new(store.clone()),
        thumbnail: GetThumbnail::new(
            Arc::new(PdftoppmThumbnailer::open(root, shared.thumbnails.clone())?),
            Arc::new(FfmpegThumbnailer::open(root, shared.thumbnails.clone())?),
        ),
        upload: UploadFile::new(incoming.clone()),
        upload_tags: lar_application::files::ManageUploadTags::new(incoming.clone()),
        save_text: SaveText::new(store.clone()),
        start_upload: StartUpload::new(store.clone(), uploads.clone()),
        upload_status: UploadStatus::new(uploads.clone()),
        append_upload: AppendUpload::new(incoming, uploads.clone()),
        cancel_upload: CancelUpload::new(uploads),
        create_dir: CreateDirectory::new(store.clone()),
        rename: RenameEntry::new(store.clone()).with_bindings(bindings.clone()),
        move_entry: MoveEntry::new(store.clone()).with_bindings(bindings.clone()),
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
        info,
        get_sidebar: GetSidebar::new(sidebar.clone()),
        set_sidebar: SetSidebar::new(sidebar),
        trash: TrashEntry::new(trash.clone()).with_bindings(bindings.clone()),
        list_trash: ListTrash::new(trash.clone()),
        restore: RestoreFromTrash::new(trash.clone()),
        delete_from_trash: DeleteFromTrash::new(trash),
        homes: None,
    })
}

/// Folder, account and grant. Sharing a personal folder does not merge the two views.
type MemberView = (String, i64, Option<i64>);

/// Members' home folders under `<files root>/Users/<username>`, and the folders shared with
/// them, built on first use.
pub struct MemberHomes {
    root: PathBuf,
    shared: Shared,
    grants: ListFolderGrants,
    // Std mutex: only held to read or insert, never across an await.
    built: Mutex<HashMap<MemberView, FilesState>>,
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

    fn cached(&self, key: &MemberView) -> Option<FilesState> {
        self.built.lock().ok()?.get(key).cloned()
    }

    /// The use cases rooted at `folder`, built once per folder and member.
    async fn rooted_at(
        &self,
        folder: RelativePath,
        user: &User,
        space: Option<i64>,
    ) -> Result<FilesState, DomainError> {
        let key = (folder.as_str().to_owned(), user.id, space);
        if let Some(state) = self.cached(&key) {
            return Ok(state);
        }
        let scope = space.is_none().then_some(UploadTagScope::Member(user.id));
        let shared = Shared {
            uploads: Arc::new(self.shared.uploads.for_member(user.id, space, &folder)),
            ..self.shared.clone()
        };
        let dir = self.root.join(folder.as_str());
        let sidebar = Arc::new(SqliteSidebarStore::for_member(self.shared.db.clone(), user.id));
        let trash = Arc::new(HomeTrash::new(self.shared.trash.clone(), folder));
        // Opening creates the folder and resolves real paths: blocking file-system calls.
        let state =
            tokio::task::spawn_blocking(move || files_for_view(&dir, sidebar, trash, &shared, None, scope))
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
        let state = self.rooted_at(folder, user, space).await?;
        Ok(MemberFiles { state, writable })
    }
}
