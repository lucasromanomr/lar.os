//! Activity timeline: every change someone made through the API, who made it and when.

mod activity_store;
mod change;

pub use activity_store::{ActivityStore, KEEP_AT_MOST};
pub use change::{Change, NewChange};
