//! Link shortcuts: web addresses the user pins to the desktop and the home
//! screen, such as a router page or a service running on another machine.
//! Each shows the site's icon, a picture of the user's choice or a plain tile.

mod icon_fetcher;
mod icon_image;
mod link;
mod link_icon;
mod link_store;
mod link_url;

pub use icon_fetcher::IconFetcher;
pub use icon_image::{IconImage, ImageType};
pub use link::{Link, LinkTitle, NewLink};
pub use link_icon::LinkIcon;
pub use link_store::LinkStore;
pub use link_url::LinkUrl;
