//! Tests of the wallpaper decode check on images made on the spot.

use std::io::Cursor;

use image::{ImageBuffer, Rgb};

use super::*;

/// A noisy picture, so compressed formats cannot shrink it to a few bytes.
pub(crate) fn encoded(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    let img = ImageBuffer::from_fn(width, height, |x, y| {
        Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8])
    });
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, format).unwrap();
    out.into_inner()
}

fn check(bytes: &[u8]) -> Result<(), DomainError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("upload");
    std::fs::write(&path, bytes).unwrap();
    check_image(&path)
}

fn code(result: Result<(), DomainError>) -> &'static str {
    match result {
        Err(DomainError::Rule { code, .. }) => code,
        other => panic!("expected a rule error, got {other:?}"),
    }
}

const FORMATS: [ImageFormat; 3] = [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP];

#[test]
fn accepts_whole_images_of_the_three_formats() {
    for format in FORMATS {
        check(&encoded(format, 64, 48)).unwrap_or_else(|e| panic!("{format:?}: {e}"));
    }
}

#[test]
fn refuses_truncated_images() {
    for format in FORMATS {
        let whole = encoded(format, 64, 48);
        let cut = &whole[..whole.len() * 2 / 3];
        assert_eq!(code(check(cut)), "wallpaper_unreadable", "{format:?}");
    }
}

#[test]
fn refuses_corrupt_data_behind_a_valid_signature() {
    let mut png = encoded(ImageFormat::Png, 64, 48);
    let middle = png.len() / 2;
    png[middle..middle + 16].fill(0xAA);
    assert_eq!(code(check(&png)), "wallpaper_unreadable");
    assert_eq!(
        code(check(b"\x89PNG\r\n\x1a\nnot really")),
        "wallpaper_unreadable"
    );
}

#[test]
fn refuses_other_formats() {
    let gif = b"GIF89a\x01\0\x01\0\0\0\0;";
    assert_eq!(code(check(gif)), "wallpaper_unreadable");
}

#[test]
fn refuses_images_past_the_size_limit_before_decoding_them() {
    // Refused on the dimensions in its header, before any pixel is decoded.
    for format in FORMATS {
        let wide = encoded(format, MAX_WALLPAPER_SIDE + 1, 1);
        assert_eq!(code(check(&wide)), "wallpaper_too_many_pixels", "{format:?}");
        let tall = encoded(format, 1, MAX_WALLPAPER_SIDE + 1);
        assert_eq!(code(check(&tall)), "wallpaper_too_many_pixels", "{format:?}");
    }
}
