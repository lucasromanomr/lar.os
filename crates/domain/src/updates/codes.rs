//! The stable error codes of the updates feature, built in one place so the
//! use cases, the adapters and the UI catalog agree on every spelling.

use crate::DomainError;

/// Builders of every updates error the UI words in the user's language.
#[derive(Debug)]
pub struct UpdateError;

impl UpdateError {
    /// GitHub's request quota is exhausted; `retry_at` is the next eligible time in UTC.
    pub fn rate_limited(retry_at: impl ToString) -> DomainError {
        DomainError::rate_limited_rule("update_rate_limited", "GitHub is limiting update requests")
            .with("retryAt", retry_at)
    }

    /// `LAR_UPDATE_REPO` is empty: no checks, no installs (503).
    pub fn disabled() -> DomainError {
        DomainError::unavailable_rule(
            "updates_disabled",
            "updates are turned off (LAR_UPDATE_REPO is empty)",
        )
    }

    /// GitHub could not be reached or answered something unreadable (503).
    pub fn check_failed(reason: impl std::fmt::Display) -> DomainError {
        DomainError::unavailable_rule(
            "update_check_failed",
            format!("could not check for updates: {reason}"),
        )
    }

    /// Another install (or a check during an install) is running (409).
    pub fn in_progress() -> DomainError {
        DomainError::conflict("update_in_progress", "an update is already being installed")
    }

    /// Install asked while the channel has nothing newer (409).
    pub fn not_available() -> DomainError {
        DomainError::conflict("update_not_available", "no newer version on this channel")
    }

    /// Not running from `/opt/lar`, or no `systemd-run` (409).
    pub fn not_installable(reason: impl std::fmt::Display) -> DomainError {
        DomainError::conflict(
            "update_not_installable",
            format!("this LarOS cannot install updates: {reason}"),
        )
    }

    /// The release lacks this processor's archive or checksum file.
    pub fn package_missing(arch: &str) -> DomainError {
        DomainError::conflict(
            "update_package_missing",
            format!("the release has no package for {arch}"),
        )
        .with("arch", arch)
    }

    /// The download broke, or was larger than allowed.
    pub fn download_failed(reason: impl std::fmt::Display) -> DomainError {
        DomainError::conflict(
            "update_download_failed",
            format!("the update download failed: {reason}"),
        )
    }

    /// The archive's SHA-256 differs from its checksum file.
    pub fn checksum_mismatch() -> DomainError {
        DomainError::conflict(
            "update_checksum_mismatch",
            "the downloaded package does not match its checksum",
        )
    }

    /// The archive or its checksum file breaks the package contract.
    pub fn package_invalid(reason: impl std::fmt::Display) -> DomainError {
        DomainError::conflict(
            "update_package_invalid",
            format!("the update package is not valid: {reason}"),
        )
    }

    /// The installer could not start, or LarOS did not come back in time.
    pub fn install_failed(reason: impl std::fmt::Display) -> DomainError {
        DomainError::conflict(
            "update_install_failed",
            format!("the update could not be installed: {reason}"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_has_its_code() {
        let codes = [
            UpdateError::disabled(),
            UpdateError::check_failed("x"),
            UpdateError::in_progress(),
            UpdateError::not_available(),
            UpdateError::not_installable("x"),
            UpdateError::package_missing("aarch64"),
            UpdateError::download_failed("x"),
            UpdateError::checksum_mismatch(),
            UpdateError::package_invalid("x"),
            UpdateError::install_failed("x"),
        ]
        .map(|e| e.code().unwrap_or_default());
        assert_eq!(
            codes,
            [
                "updates_disabled",
                "update_check_failed",
                "update_in_progress",
                "update_not_available",
                "update_not_installable",
                "update_package_missing",
                "update_download_failed",
                "update_checksum_mismatch",
                "update_package_invalid",
                "update_install_failed",
            ]
        );
    }
}
