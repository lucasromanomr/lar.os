//! Share links: files and folders anyone with the link can open.

use std::sync::Arc;

use lar_api::share_links::ShareLinksState;
use lar_application::share_links::{
    CreateShareLink, DeleteShareLink, DownloadShared, ListShareLinks, ListSharedFolder, OpenShare,
    ShareAccess, UnlockShare,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::{Argon2PasswordHasher, OsTokenSource, SystemClock};
use lar_infrastructure::share_links::{LocalShareContent, SqliteShareLinkRepository};

/// `share_content` reads what a link shows, never outside it.
pub fn build(
    db: SqlitePool,
    share_content: Arc<LocalShareContent>,
    hasher: Arc<Argon2PasswordHasher>,
    tokens: Arc<OsTokenSource>,
    clock: Arc<SystemClock>,
) -> ShareLinksState {
    let share_repo = Arc::new(SqliteShareLinkRepository::new(db));
    let share_access = ShareAccess::new(share_repo.clone(), clock.clone());
    ShareLinksState {
        create: CreateShareLink::new(
            share_repo.clone(),
            share_content.clone(),
            hasher.clone(),
            tokens.clone(),
            clock.clone(),
        ),
        list: ListShareLinks::new(share_repo.clone(), clock.clone()),
        delete: DeleteShareLink::new(share_repo),
        open: OpenShare::new(share_access.clone(), share_content.clone()),
        unlock: UnlockShare::new(share_access.clone(), hasher.clone(), tokens.clone()),
        list_folder: ListSharedFolder::new(share_access.clone(), share_content.clone()),
        download: DownloadShared::new(share_access, share_content),
    }
}
