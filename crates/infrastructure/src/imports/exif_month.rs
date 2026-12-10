//! The month a photo was taken, from its EXIF `DateTimeOriginal`, read only
//! from the first bytes of the file so a 50 MB raw costs one small read.

use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use exif::{In, Tag, Value};
use lar_domain::imports::YearMonth;

/// Bytes read from the start of a file: EXIF sits there in JPEG, HEIF from
/// phones and TIFF-based raws (DNG, CR2, NEF, ARW).
const HEAD: u64 = 256 * 1024;

/// Extensions worth opening; everything else uses the modification time.
const WITH_EXIF: &[&str] = &[
    "jpg", "jpeg", "heic", "heif", "tif", "tiff", "dng", "cr2", "nef", "nrw", "arw", "orf", "rw2", "pef",
    "srw", "webp", "png",
];

/// Blocking. `None` when the file has no readable date in its head.
pub(super) fn taken_month(path: &Path) -> Option<YearMonth> {
    let ext = path.extension()?.to_str()?;
    if !WITH_EXIF.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
        return None;
    }
    let mut head = Vec::new();
    File::open(path).ok()?.take(HEAD).read_to_end(&mut head).ok()?;
    month_in(head)
}

fn month_in(head: Vec<u8>) -> Option<YearMonth> {
    let reader = exif::Reader::new();
    let tiff = head.starts_with(b"II*\0") || head.starts_with(b"MM\0*");
    let exif = if tiff {
        reader.read_raw(head).ok()?
    } else {
        reader.read_from_container(&mut Cursor::new(head)).ok()?
    };
    let field = exif.get_field(Tag::DateTimeOriginal, In::PRIMARY)?;
    let Value::Ascii(parts) = &field.value else {
        return None;
    };
    let date = exif::DateTime::from_ascii(parts.first()?).ok()?;
    YearMonth::new(date.year, date.month)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal little-endian TIFF with IFD0 -> Exif IFD -> DateTimeOriginal.
    fn tiff_with_date(date: &str) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"II*\0");
        b.extend_from_slice(&8u32.to_le_bytes()); // IFD0 at 8
        // IFD0: one entry, ExifIFDPointer (0x8769, LONG) -> 26
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&0x8769u16.to_le_bytes());
        b.extend_from_slice(&4u16.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&26u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes()); // no next IFD
        // Exif IFD at 26: DateTimeOriginal (0x9003, ASCII, 20) -> 44
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&0x9003u16.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&20u32.to_le_bytes());
        b.extend_from_slice(&44u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(date.as_bytes());
        b.push(0);
        b
    }

    #[test]
    fn reads_the_month_from_a_tiff_header() {
        assert_eq!(
            month_in(tiff_with_date("2021:03:04 05:06:07")),
            YearMonth::new(2021, 3)
        );
        assert_eq!(month_in(tiff_with_date("    :  :     :  :  ")), None);
        assert_eq!(month_in(b"not an image".to_vec()), None);
    }

    #[test]
    fn only_opens_image_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dng = tmp.path().join("a.DNG");
        std::fs::write(&dng, tiff_with_date("2020:12:31 23:59:59")).unwrap();
        assert_eq!(taken_month(&dng), YearMonth::new(2020, 12));
        let txt = tmp.path().join("a.txt");
        std::fs::write(&txt, tiff_with_date("2020:12:31 23:59:59")).unwrap();
        assert_eq!(taken_month(&txt), None);
    }
}
