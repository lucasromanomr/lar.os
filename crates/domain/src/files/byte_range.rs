/// A byte range the client asked for, before the file size is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteRange {
    /// `bytes=a-` or `bytes=a-b` (inclusive end).
    From { start: u64, end: Option<u64> },
    /// `bytes=-n`: the last `n` bytes.
    Last(u64),
}

impl ByteRange {
    /// Inclusive `(first, last)` byte positions within a file of `size` bytes,
    /// or `None` when nothing of the file falls in the range (HTTP 416).
    /// An end past the file is clamped, as HTTP requires.
    pub fn resolve(self, size: u64) -> Option<(u64, u64)> {
        let last_byte = size.checked_sub(1)?;
        match self {
            Self::From { start, end } => {
                if start > last_byte || end.is_some_and(|e| e < start) {
                    return None;
                }
                Some((start, end.map_or(last_byte, |e| e.min(last_byte))))
            }
            Self::Last(0) => None,
            Self::Last(n) => Some((size.saturating_sub(n), last_byte)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ByteRange::{self, *};

    fn from(start: u64, end: Option<u64>) -> ByteRange {
        From { start, end }
    }

    #[test]
    fn resolves_against_the_file_size() {
        assert_eq!(from(0, Some(0)).resolve(10), Some((0, 0)));
        assert_eq!(from(2, Some(5)).resolve(10), Some((2, 5)));
        assert_eq!(from(2, None).resolve(10), Some((2, 9)));
        assert_eq!(from(9, None).resolve(10), Some((9, 9)));
        assert_eq!(from(5, Some(999)).resolve(10), Some((5, 9)));
        assert_eq!(Last(3).resolve(10), Some((7, 9)));
        assert_eq!(Last(50).resolve(10), Some((0, 9)));
    }

    #[test]
    fn unsatisfiable_ranges() {
        assert_eq!(from(10, None).resolve(10), None);
        assert_eq!(from(11, Some(20)).resolve(10), None);
        assert_eq!(from(5, Some(4)).resolve(10), None);
        assert_eq!(Last(0).resolve(10), None);
        assert_eq!(from(0, None).resolve(0), None);
        assert_eq!(Last(5).resolve(0), None);
        assert_eq!(from(u64::MAX, Some(u64::MAX)).resolve(u64::MAX), None);
    }
}
