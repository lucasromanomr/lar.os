//! Link shortcut adapters: the SQLite table and the icon fetcher.

mod http_icon_fetcher;
mod page_icons;
mod sqlite_link_store;

pub use http_icon_fetcher::HttpIconFetcher;
pub use sqlite_link_store::SqliteLinkStore;
