mod get_settings;
mod get_wallpaper;
mod image_head;
mod update_settings;
mod upload_wallpaper;

#[cfg(test)]
mod fakes;

pub use get_settings::GetSettings;
pub use get_wallpaper::GetWallpaper;
pub use update_settings::UpdateSettings;
pub use upload_wallpaper::UploadWallpaper;
