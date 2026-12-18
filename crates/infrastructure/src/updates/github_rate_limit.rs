//! Interprets the quota and retry headers of GitHub's releases API.

use reqwest::StatusCode;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use time::{Duration, OffsetDateTime};

/// The next time to ask GitHub, with a one-minute fallback for missing or invalid times.
pub(super) fn retry_at(
    status: StatusCode,
    headers: &HeaderMap,
    now: OffsetDateTime,
) -> Option<OffsetDateTime> {
    if !matches!(status, StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS) {
        return None;
    }
    let remaining = headers.get("x-ratelimit-remaining").and_then(|v| v.to_str().ok());
    let retry_after = headers.get(RETRY_AFTER);
    if remaining != Some("0") && retry_after.is_none() {
        return None;
    }
    let reset = headers
        .get("x-ratelimit-reset")
        .filter(|_| remaining == Some("0"))
        .and_then(|v| v.to_str().ok()?.parse().ok())
        .and_then(|s| OffsetDateTime::from_unix_timestamp(s).ok());
    // GitHub sends Retry-After as a number of seconds.
    let after = retry_after
        .and_then(|v| v.to_str().ok()?.parse::<i64>().ok())
        .filter(|seconds| *seconds >= 0)
        .and_then(|seconds| now.checked_add(Duration::seconds(seconds)));
    reset
        .into_iter()
        .chain(after)
        .max()
        .or_else(|| now.checked_add(Duration::minutes(1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    #[test]
    fn retry_after_uses_seconds_from_now_for_a_secondary_limit() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static("125"));
        headers.insert("x-ratelimit-remaining", HeaderValue::from_static("25"));
        headers.insert("x-ratelimit-reset", HeaderValue::from_static("3600"));
        assert_eq!(
            retry_at(StatusCode::TOO_MANY_REQUESTS, &headers, now),
            Some(now + Duration::seconds(125))
        );
    }
}
