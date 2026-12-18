mod compress;
mod copy;
mod create_dir;
mod delete_from_trash;
pub(crate) mod download;
mod entry;
mod extract;
mod folder_tags;
mod get_sidebar;
mod homes;
mod identify;
mod index;
mod info;
mod list;
mod list_trash;
mod move_entry;
mod preview_upload_tags;
mod rename;
mod restore_from_trash;
mod resumable;
mod save_text;
mod search;
mod set_sidebar;
mod set_tags;
mod set_upload_tags;
mod tagged;
mod thumbnail;
mod trash;
mod upload;
mod upload_tags;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, post, put};
use lar_application::files::{
    AppendUpload, CancelUpload, CompressEntries, CopyEntry, CreateDirectory, DeleteFromTrash, DownloadFile,
    ExtractArchive, FindTagged, GetEntryInfo, GetFileIndexStatus, GetSidebar, GetThumbnail, IdentifyFile,
    ListDirectory, ListFolderTags, ListTrash, MoveEntry, RenameEntry, RestoreFromTrash, SaveText,
    SearchFiles, SetFileIndex, SetSidebar, SetTags, StartUpload, TrashEntry, UploadFile, UploadStatus,
};

pub use compress::CompressRequest;
pub use copy::CopyRequest;
pub use create_dir::CreateDirRequest;
pub(crate) use entry::rfc3339;
pub use entry::{EntryDto, EntryKindDto};
pub use extract::ExtractRequest;
pub use folder_tags::{FolderTagsDto, TaggedItemDto};
pub use get_sidebar::SidebarDto;
pub use homes::{Files, HomeFolders, Homes, MemberFiles};
pub use identify::FileIdentityDto;
pub use index::{FileIndexDto, SetFileIndexRequest};
pub use info::EntryInfoDto;
pub use list::ListingDto;
pub use list_trash::TrashItemDto;
pub use move_entry::MoveRequest;
pub use rename::RenameRequest;
pub use resumable::{AppendUploadDto, StartUploadRequest, UploadSessionDto};
pub use search::SearchResultDto;
pub use set_sidebar::SetSidebarRequest;
pub use set_tags::SetTagsRequest;
pub use trash::{TrashRequest, TrashedDto};
pub use upload_tags::UploadTagRuleDto;

/// Use cases of the files feature.
#[derive(Debug, Clone)]
pub struct FilesState {
    pub list: ListDirectory,
    pub download: DownloadFile,
    pub thumbnail: GetThumbnail,
    pub upload: UploadFile,
    pub save_text: SaveText,
    pub start_upload: StartUpload,
    pub upload_status: UploadStatus,
    pub append_upload: AppendUpload,
    pub cancel_upload: CancelUpload,
    pub create_dir: CreateDirectory,
    pub rename: RenameEntry,
    pub move_entry: MoveEntry,
    pub copy: CopyEntry,
    pub compress: CompressEntries,
    pub extract: ExtractArchive,
    pub info: GetEntryInfo,
    pub identify: IdentifyFile,
    pub search: SearchFiles,
    pub index_status: GetFileIndexStatus,
    pub set_index: SetFileIndex,
    pub folder_tags: ListFolderTags,
    pub set_tags: SetTags,
    pub upload_tags: lar_application::files::ManageUploadTags,
    pub find_tagged: FindTagged,
    pub get_sidebar: GetSidebar,
    pub set_sidebar: SetSidebar,
    pub trash: TrashEntry,
    pub list_trash: ListTrash,
    pub restore: RestoreFromTrash,
    pub delete_from_trash: DeleteFromTrash,
    /// Members' home folders; `None` lets every user see the whole files root.
    pub homes: Homes,
}

/// Routes under `/api/v1/files`.
pub fn routes(state: FilesState) -> Router {
    Router::new()
        .route("/list", get(list::handle))
        .route("/download", get(download::handle))
        .route("/thumbnail", get(thumbnail::handle))
        // Uploads stream to disk, so the default 2 MB body limit does not apply here.
        .route("/upload", post(upload::handle).layer(DefaultBodyLimit::disable()))
        .route("/uploads", post(resumable::start::handle))
        .route(
            "/uploads/{id}",
            get(resumable::status::handle)
                .patch(resumable::append::handle)
                .delete(resumable::cancel::handle)
                .layer(DefaultBodyLimit::disable()),
        )
        .route("/text", put(save_text::handle).layer(DefaultBodyLimit::disable()))
        .route("/mkdir", post(create_dir::handle))
        .route("/rename", post(rename::handle))
        .route("/move", post(move_entry::handle))
        .route("/copy", post(copy::handle))
        .route("/compress", post(compress::handle))
        .route("/extract", post(extract::handle))
        .route("/info", get(info::handle))
        .route("/identify", get(identify::handle))
        .route("/search", get(search::handle))
        .route("/index", get(index::get).put(index::put))
        .route("/index/refresh", post(index::refresh))
        .route("/tags", get(folder_tags::handle).put(set_tags::handle))
        .route(
            "/upload-tags",
            get(upload_tags::handle).put(set_upload_tags::handle),
        )
        .route("/upload-tags/preview", post(preview_upload_tags::handle))
        .route("/tagged", get(tagged::handle))
        .route("/sidebar", get(get_sidebar::handle).put(set_sidebar::handle))
        .route("/trash", post(trash::handle).get(list_trash::handle))
        .route("/trash/{id}/restore", post(restore_from_trash::handle))
        .route("/trash/{id}", delete(delete_from_trash::handle))
        .with_state(state)
}

/// Query flags such as `inline=1` or `overwrite=1`.
fn flag(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true"))
}
