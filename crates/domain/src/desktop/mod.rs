//! Desktop layout: where the user dragged each icon on the computer desktop
//! (installed apps and other shortcuts), kept on the server so every browser
//! shows the same arrangement.

mod layout;
mod layout_store;

pub use layout::{DesktopItem, DesktopItemId, DesktopLayout, MAX_COORDINATE, MAX_ITEMS};
pub use layout_store::DesktopLayoutStore;
