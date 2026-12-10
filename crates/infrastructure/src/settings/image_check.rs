//! Decodes an uploaded wallpaper completely before it replaces the current one.
//!
//! The first bytes only say which format a file claims to be; a truncated or
//! damaged file with a valid signature would still break the wallpaper on
//! every device. Decoding every pixel, under limits on size and memory, is the
//! only check that catches it.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use image::{ImageError, ImageFormat, ImageReader, Limits};
use lar_domain::DomainError;
use lar_domain::settings::{ImageKind, MAX_WALLPAPER_SIDE};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Most memory the decoder may take: an 8-bit RGBA image at the largest size.
const MAX_ALLOC: u64 = MAX_WALLPAPER_SIDE as u64 * MAX_WALLPAPER_SIDE as u64 * 4;

/// Checks that the file at `path` is a whole JPEG, PNG or WebP image of at
/// most [`MAX_WALLPAPER_SIDE`] pixels per side. Blocking: decoding takes CPU
/// time and up to about `MAX_ALLOC` bytes, so call it from `spawn_blocking`.
pub(super) fn check_image(path: &Path) -> Result<(), DomainError> {
    let mut head = Vec::with_capacity(ImageKind::HEAD_LEN);
    File::open(path)
        .and_then(|f| f.take(ImageKind::HEAD_LEN as u64).read_to_end(&mut head))
        .map_err(|e| DomainError::external("wallpaper", e))?;
    match ImageKind::sniff(&head) {
        Some(ImageKind::Jpeg) => check_jpeg(path),
        Some(ImageKind::Png) => check_with_image(path, ImageFormat::Png),
        Some(ImageKind::Webp) => check_with_image(path, ImageFormat::WebP),
        None => Err(unreadable("not a JPEG, PNG or WebP image")),
    }
}

/// JPEG goes straight to zune-jpeg in strict mode: through the `image` crate
/// it runs lenient and paints the missing part of a truncated file grey.
fn check_jpeg(path: &Path) -> Result<(), DomainError> {
    let file = File::open(path).map_err(|e| DomainError::external("wallpaper", e))?;
    // The decoder's own size limit fails with a generic format error, so the
    // header is read first and the size checked here.
    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .set_max_width(usize::from(u16::MAX))
        .set_max_height(usize::from(u16::MAX));
    let mut decoder = JpegDecoder::new_with_options(BufReader::new(file), options);
    decoder.decode_headers().map_err(|e| unreadable(&e.to_string()))?;
    let side = MAX_WALLPAPER_SIDE as usize;
    if decoder.dimensions().is_none_or(|(w, h)| w > side || h > side) {
        return Err(too_many_pixels());
    }
    decoder.decode().map(drop).map_err(|e| unreadable(&e.to_string()))
}

/// PNG and WebP decoders already fail on missing or damaged data.
fn check_with_image(path: &Path, format: ImageFormat) -> Result<(), DomainError> {
    let file = File::open(path).map_err(|e| DomainError::external("wallpaper", e))?;
    let mut reader = ImageReader::with_format(BufReader::new(file), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_WALLPAPER_SIDE);
    limits.max_image_height = Some(MAX_WALLPAPER_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    match reader.decode() {
        Ok(_) => Ok(()),
        Err(ImageError::Limits(_)) => Err(too_many_pixels()),
        // Truncated data shows up as decoding or I/O (unexpected end) errors alike.
        Err(e) => Err(unreadable(&e.to_string())),
    }
}

fn too_many_pixels() -> DomainError {
    DomainError::invalid(
        "wallpaper_too_many_pixels",
        format!("the wallpaper exceeds {MAX_WALLPAPER_SIDE} pixels per side"),
    )
    .with("max", MAX_WALLPAPER_SIDE)
}

fn unreadable(why: &str) -> DomainError {
    DomainError::invalid(
        "wallpaper_unreadable",
        format!("the wallpaper image cannot be read: {why}"),
    )
}

#[cfg(test)]
#[path = "image_check_tests.rs"]
pub(super) mod tests;
