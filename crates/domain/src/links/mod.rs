//! Link shortcuts: web addresses the user pins to the desktop and the home
//! screen, such as a router page or a service running on another machine.

mod link;
mod link_store;
mod link_url;

pub use link::{Link, LinkTitle, NewLink};
pub use link_store::LinkStore;
pub use link_url::LinkUrl;
