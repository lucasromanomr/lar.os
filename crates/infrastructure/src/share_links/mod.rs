//! Adapters of the share-links feature: the SQLite link store and the
//! read-only view of the files root that links serve.

mod local_share_content;
mod sqlite_share_link_repository;

pub use local_share_content::LocalShareContent;
pub use sqlite_share_link_repository::SqliteShareLinkRepository;
