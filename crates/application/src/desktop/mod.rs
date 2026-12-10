//! Use cases of the desktop layout.

#[cfg(test)]
mod fakes;
mod get_desktop_layout;
mod save_desktop_layout;

pub use get_desktop_layout::GetDesktopLayout;
pub use save_desktop_layout::SaveDesktopLayout;
