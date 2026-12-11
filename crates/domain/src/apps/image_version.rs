//! Which build of each image an app runs, and what is newer.
//!
//! A moving tag such as `latest` is only a pointer: the container keeps the
//! build it was created from until the app is updated. So the version shown
//! comes from the image itself, never from the tag alone.

use std::collections::BTreeMap;

use time::OffsetDateTime;

use super::{ImageRef, short_digest};

/// Image label that carries the version an image was built from.
pub const VERSION_LABEL: &str = "org.opencontainers.image.version";

/// How an app follows the tags its Compose file names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ImagePolicy {
    /// Run what the tag points to; new builds of moving tags are reported.
    #[default]
    Follow,
    /// Run these exact builds, by service (`repository[:tag]@sha256:…`),
    /// whatever their tags point to now. No new builds are looked for.
    Pinned(BTreeMap<String, ImageRef>),
}

impl ImagePolicy {
    /// Whether the app is pinned.
    pub fn is_pinned(&self) -> bool {
        matches!(self, Self::Pinned(_))
    }

    /// The pinned reference that replaces `base` in `service`. A pin made for
    /// another image (the app was updated to a new tag since) is ignored.
    pub fn pin_for(&self, service: &str, base: &ImageRef) -> Option<&ImageRef> {
        let Self::Pinned(pins) = self else {
            return None;
        };
        pins.get(service).filter(|pin| {
            base.digest.is_none()
                && pin.digest.is_some()
                && pin.repository == base.repository
                && pin.tag == base.tag
        })
    }
}

/// What Docker knows about an image on this machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalImage {
    /// Registry digests (`repository@sha256:…`); empty for images built here.
    pub repo_digests: Vec<String>,
    /// The [`VERSION_LABEL`] label, when the image has one.
    pub version: Option<String>,
    /// When the image was built.
    pub created: Option<OffsetDateTime>,
    /// The user it runs as (`Config.User`); `None` or empty means root.
    pub user: Option<String>,
    /// Platform of this build, as `os/architecture` when known.
    pub platform: Option<String>,
}

impl LocalImage {
    /// The registry digest (`sha256:…`), preferring the one recorded for `repository`.
    pub fn digest(&self, repository: &str) -> Option<String> {
        let split = |d: &String| {
            d.split_once('@')
                .map(|(repo, digest)| (repo.to_owned(), digest.to_owned()))
        };
        let all: Vec<(String, String)> = self.repo_digests.iter().filter_map(split).collect();
        all.iter()
            .find(|(repo, _)| repo == repository || repository.ends_with(&format!("/{repo}")))
            .or_else(|| all.first())
            .map(|(_, digest)| digest.clone())
    }
}

/// What kind of newer image is available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateKind {
    /// Another tag or version (`1.2` → `1.3`).
    Version,
    /// The same moving tag now points to another build.
    NewBuild,
}

/// A newer image for a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableImage {
    pub kind: UpdateKind,
    /// The version it brings, when known (never for a new build: the
    /// registry does not tell it without downloading the image).
    pub version: Option<String>,
    /// Short registry digest of the new build.
    pub digest: Option<String>,
}

/// The image one service runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceImage {
    pub service: String,
    /// Repository without the tag (`ghcr.io/immich-app/server`).
    pub image: String,
    pub tag: Option<String>,
    /// Whether the tag is a moving pointer (see [`ImageRef::is_moving`]).
    pub moving: bool,
    /// Whether the app runs a pinned build of this image.
    pub pinned: bool,
    /// Best human version: the image label, else a fixed tag, else the short digest.
    pub current_version: String,
    /// Short registry digest of the build in use.
    pub current_digest: Option<String>,
    /// When the build in use was made.
    pub built: Option<OffsetDateTime>,
    /// A newer image, when the last check found one.
    pub available: Option<AvailableImage>,
}

impl ServiceImage {
    /// Describes `service` running `base` (as the app's file names it), with
    /// what Docker says about the local image when it is there.
    pub fn running(service: &str, base: &ImageRef, local: Option<&LocalImage>, pinned: bool) -> Self {
        let digest = local
            .and_then(|l| l.digest(&base.repository))
            .or_else(|| base.digest.clone())
            .map(|d| short_digest(&d));
        let label = local
            .and_then(|l| l.version.clone())
            .filter(|v| !v.trim().is_empty());
        let current_version = label
            .or_else(|| base.tag.clone().filter(|_| !base.is_moving()))
            .or_else(|| digest.clone())
            .unwrap_or_else(|| base.tag_or_latest().to_owned());
        Self {
            service: service.to_owned(),
            image: base.repository.clone(),
            tag: base.tag.clone(),
            moving: base.is_moving(),
            pinned,
            current_version,
            current_digest: digest,
            built: local.and_then(|l| l.created),
            available: None,
        }
    }
}

#[cfg(test)]
#[path = "image_version_tests.rs"]
mod tests;
