//! Releases as the feed lists them, and the newest one per channel.

use super::{PackageRef, Version};
use crate::settings::UpdateChannel;

/// Longest release notes kept, in characters; the rest is cut.
pub const MAX_NOTES_CHARS: usize = 20_000;

/// A downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    /// File name, such as `lar-0.2.0-aarch64.tar.gz`.
    pub name: String,
    /// Where it downloads from.
    pub url: String,
}

/// A published (not draft) release with a `v<semver>` tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// Marked as a pre-release on GitHub: only the beta channel takes it.
    pub prerelease: bool,
    /// RFC 3339 UTC, as GitHub gives it.
    pub published_at: Option<String>,
    /// The release's page.
    pub notes_url: String,
    /// Markdown body, at most [`MAX_NOTES_CHARS`] characters.
    pub notes: String,
    pub assets: Vec<ReleaseAsset>,
}

/// `notes` cut to [`MAX_NOTES_CHARS`] characters, on a character boundary.
pub fn truncate_notes(notes: &str) -> String {
    match notes.char_indices().nth(MAX_NOTES_CHARS) {
        Some((end, _)) => format!("{}…", &notes[..end]),
        None => notes.to_owned(),
    }
}

/// The newest release of each channel. Kept instead of the whole list, so a
/// channel switch needs no new check and memory stays small.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LatestReleases {
    stable: Option<Release>,
    beta: Option<Release>,
}

impl LatestReleases {
    /// Picks the newest stable and beta releases that have both package files for `arch`.
    pub fn pick(releases: impl IntoIterator<Item = Release>, arch: &str) -> Self {
        let mut latest = Self::default();
        for release in releases {
            if PackageRef::for_release(&release, arch).is_err() {
                continue;
            }
            if !release.prerelease && newer(&release, latest.stable.as_ref()) {
                latest.stable = Some(release.clone());
            }
            if newer(&release, latest.beta.as_ref()) {
                latest.beta = Some(release);
            }
        }
        latest
    }

    /// The newest release `channel` follows.
    pub fn for_channel(&self, channel: UpdateChannel) -> Option<&Release> {
        match channel {
            UpdateChannel::Stable => self.stable.as_ref(),
            UpdateChannel::Beta => self.beta.as_ref(),
        }
    }
}

fn newer(release: &Release, than: Option<&Release>) -> bool {
    than.is_none_or(|t| release.version > t.version)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn release(tag: &str, prerelease: bool) -> Release {
        Release {
            version: Version::parse(tag).unwrap_or_else(|e| panic!("{e}")),
            prerelease,
            published_at: None,
            notes_url: format!("https://example.test/{tag}"),
            notes: String::new(),
            assets: Vec::new(),
        }
    }

    fn packaged_release(tag: &str, prerelease: bool, arch: &str) -> Release {
        let mut release = release(tag, prerelease);
        release.assets = ["", ".sha256"]
            .map(|suffix| format!("lar-{}-{arch}.tar.gz{suffix}", release.version))
            .map(|name| ReleaseAsset {
                url: format!("https://dl.test/{name}"),
                name,
            })
            .to_vec();
        release
    }

    fn picked(latest: &LatestReleases, channel: UpdateChannel) -> Option<String> {
        latest.for_channel(channel).map(|r| r.version.to_string())
    }

    #[test]
    fn stable_skips_prereleases_and_beta_takes_the_highest() {
        let latest = LatestReleases::pick(
            [
                packaged_release("v0.2.0", false, "aarch64"),
                packaged_release("v0.3.0-beta.1", true, "aarch64"),
                packaged_release("v0.1.0", false, "aarch64"),
                packaged_release("v0.3.0-beta.2", true, "aarch64"),
            ],
            "aarch64",
        );
        assert_eq!(picked(&latest, UpdateChannel::Stable).as_deref(), Some("0.2.0"));
        assert_eq!(
            picked(&latest, UpdateChannel::Beta).as_deref(),
            Some("0.3.0-beta.2")
        );
    }

    #[test]
    fn beta_takes_a_stable_release_that_is_newer() {
        let latest = LatestReleases::pick(
            [
                packaged_release("v0.3.0-beta.1", true, "aarch64"),
                packaged_release("v0.3.0", false, "aarch64"),
            ],
            "aarch64",
        );
        assert_eq!(picked(&latest, UpdateChannel::Beta).as_deref(), Some("0.3.0"));
    }

    #[test]
    fn nothing_listed_is_nothing_picked() {
        let latest = LatestReleases::pick([packaged_release("v0.3.0-beta.1", true, "aarch64")], "aarch64");
        assert_eq!(picked(&latest, UpdateChannel::Stable), None);
        assert_eq!(LatestReleases::pick([], "aarch64"), LatestReleases::default());
    }

    #[test]
    fn skips_a_newer_release_without_assets() {
        let latest = LatestReleases::pick(
            [
                release("v0.3.0", false),
                packaged_release("v0.2.0", false, "aarch64"),
            ],
            "aarch64",
        );
        assert_eq!(picked(&latest, UpdateChannel::Stable).as_deref(), Some("0.2.0"));
        assert_eq!(picked(&latest, UpdateChannel::Beta).as_deref(), Some("0.2.0"));
    }

    #[test]
    fn skips_a_newer_release_packaged_only_for_another_arch() {
        let latest = LatestReleases::pick(
            [
                packaged_release("v0.3.0-beta.1", true, "aarch64"),
                packaged_release("v0.3.0-beta.2", true, "x86_64"),
            ],
            "aarch64",
        );
        assert_eq!(
            picked(&latest, UpdateChannel::Beta).as_deref(),
            Some("0.3.0-beta.1")
        );
    }

    #[test]
    fn skips_an_archive_without_its_checksum() {
        let mut incomplete = packaged_release("v0.3.0", false, "aarch64");
        incomplete.assets.truncate(1);
        assert_eq!(
            LatestReleases::pick([incomplete], "aarch64"),
            LatestReleases::default()
        );
    }

    #[test]
    fn long_notes_are_cut_by_characters() {
        let notes = "é".repeat(MAX_NOTES_CHARS + 5);
        let cut = truncate_notes(&notes);
        assert_eq!(cut.chars().count(), MAX_NOTES_CHARS + 1);
        assert!(cut.ends_with('…'));
        assert_eq!(truncate_notes("short"), "short");
    }
}
