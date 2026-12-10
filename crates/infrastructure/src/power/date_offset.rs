use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::LocalOffset;
use time::UtcOffset;

use super::command::run;

const LIMIT: Duration = Duration::from_secs(5);

/// The machine's current UTC offset, read with `date +%z`.
///
/// A child process instead of the `time` crate's local-offset support, which
/// refuses to work in a multi-threaded program on Linux.
#[derive(Debug, Clone)]
pub struct DateOffset {
    program: PathBuf,
}

impl DateOffset {
    /// Uses another program in place of `date`, for tests.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// The real `date` from `PATH`.
    pub fn system() -> Self {
        Self::new("date")
    }
}

#[async_trait]
impl LocalOffset for DateOffset {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        let out = run("date", &self.program, ["+%z"], LIMIT).await?;
        parse_offset(out.trim()).ok_or_else(|| DomainError::external("date", format!("odd offset {out:?}")))
    }
}

/// Parses `date +%z` output: a sign and four digits, such as `-0300` or `+0530`.
fn parse_offset(raw: &str) -> Option<UtcOffset> {
    let (sign, digits) = match raw.as_bytes().first()? {
        b'+' => (1, raw.get(1..)?),
        b'-' => (-1, raw.get(1..)?),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours: i8 = digits.get(..2)?.parse().ok()?;
    let minutes: i8 = digits.get(2..)?.parse().ok()?;
    UtcOffset::from_hms(sign * hours, sign * minutes, 0).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_date_offsets() {
        assert_eq!(parse_offset("+0000"), Some(UtcOffset::UTC));
        assert_eq!(
            parse_offset("-0300"),
            Some(UtcOffset::from_hms(-3, 0, 0).unwrap())
        );
        assert_eq!(
            parse_offset("+0530"),
            Some(UtcOffset::from_hms(5, 30, 0).unwrap())
        );
        assert_eq!(
            parse_offset("-0930"),
            Some(UtcOffset::from_hms(-9, -30, 0).unwrap())
        );
        for bad in ["", "0300", "+3", "+03:00", "+0a00", "-", "+2600", "+0099"] {
            assert_eq!(parse_offset(bad), None, "{bad}");
        }
    }

    #[tokio::test]
    async fn reads_the_machine_offset() {
        // Whatever the zone of the test machine, `date` must answer something valid.
        DateOffset::system().offset().await.unwrap();
    }
}
