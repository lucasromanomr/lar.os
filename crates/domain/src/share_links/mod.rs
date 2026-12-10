//! Share links: public, revocable URLs to one file or folder of the files root.
//!
//! The token in the URL is a 32-byte secret stored only as a hash; a link can
//! expire, need a password and cap its downloads. See `docs/features/share-links.md`.

mod content;
mod link;
mod new_link;
mod repository;
mod token;

pub use content::ShareContent;
pub use link::{PasswordHash, ShareLink, ShareLinkDraft, ShareLinkId, counts_as_download};
pub use new_link::{MAX_DOWNLOADS, MAX_EXPIRY, NewShareLink, ShareLinkInput};
pub use repository::ShareLinkRepository;
pub use token::ShareToken;

use std::time::Duration;

/// How long an unlock grant (after the right password) opens a link.
pub const UNLOCK_TTL: Duration = Duration::from_secs(60 * 60);
