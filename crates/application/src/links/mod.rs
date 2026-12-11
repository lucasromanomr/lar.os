//! Use cases of link shortcuts on the desktop and home screen.

mod add_link;
#[cfg(test)]
mod fakes;
mod link_icon_image;
mod list_links;
mod remove_link;
mod update_link;

pub use add_link::{AddLink, MAX_LINKS};
pub use link_icon_image::LinkIconImage;
pub use list_links::ListLinks;
pub use remove_link::RemoveLink;
pub use update_link::UpdateLink;
