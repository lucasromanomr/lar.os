use crate::DomainError;

/// Columns and rows of a terminal window, kept within sane bounds so a client
/// cannot ask the kernel for a huge screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalSize {
    cols: u16,
    rows: u16,
}

impl TerminalSize {
    pub const COLS: std::ops::RangeInclusive<u16> = 10..=500;
    pub const ROWS: std::ops::RangeInclusive<u16> = 5..=200;

    pub fn new(cols: u16, rows: u16) -> Result<Self, DomainError> {
        if !Self::COLS.contains(&cols) || !Self::ROWS.contains(&rows) {
            return Err(DomainError::Invalid(format!(
                "terminal size must be 10-500 columns and 5-200 rows, got {cols}x{rows}"
            )));
        }
        Ok(Self { cols, rows })
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }
}

impl Default for TerminalSize {
    fn default() -> Self {
        Self { cols: 80, rows: 24 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_bounds() {
        assert!(TerminalSize::new(10, 5).is_ok());
        assert!(TerminalSize::new(500, 200).is_ok());
        assert_eq!(TerminalSize::default(), TerminalSize::new(80, 24).unwrap());
    }

    #[test]
    fn rejects_out_of_range() {
        for (c, r) in [(9, 24), (501, 24), (80, 4), (80, 201), (0, 0)] {
            assert!(matches!(TerminalSize::new(c, r), Err(DomainError::Invalid(_))));
        }
    }
}
