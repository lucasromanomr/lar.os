//! Per-service Docker tags. Keep the repository in the original Compose file.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::ComposeFile;
use crate::DomainError;
use crate::apps::{ImageRef, ImageTagOverride};

/// A YAML comment keeps the saved file readable by older versions and by
/// image cleanup. It never becomes part of a running or editable file.
const ROLLBACK_TAGS: &str = "# laros-image-tags ";

/// Docker's tag grammar admits no repository, digest or Compose interpolation.
fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 128
        && !tag.starts_with(['.', '-'])
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// Digests and expressions must keep their original meaning.
pub(super) fn editable(service: &Map<String, Value>) -> Option<ImageRef> {
    let raw = service.get("image")?.as_str()?;
    if raw.is_empty() || raw.contains(['$', '@']) || raw.chars().any(char::is_whitespace) {
        return None;
    }
    let image = ImageRef::parse(raw);
    (!image.repository.is_empty() && valid_tag(image.tag_or_latest())).then_some(image)
}

impl ComposeFile {
    /// Keep the base file intact and remember which tags the rollback aliases
    /// actually name. A later settings change must not redirect those aliases.
    pub fn rollback_yaml(&self, tags: &[ImageTagOverride]) -> Result<String, DomainError> {
        let base = self.to_yaml()?;
        if tags.is_empty() {
            return Ok(base);
        }
        let tags: BTreeMap<_, _> = tags.iter().map(|item| (&item.service, &item.tag)).collect();
        let json = serde_json::to_string(&tags).map_err(|e| DomainError::external("rollback tags", e))?;
        Ok(format!("{ROLLBACK_TAGS}{json}\n{base}"))
    }

    /// The original file alongside the references used to save the images.
    /// Older backups predate tag overrides and contain just the base file.
    pub fn parse_rollback(yaml: &str) -> Result<(Self, Self), DomainError> {
        let Some((json, base)) = yaml.strip_prefix(ROLLBACK_TAGS).and_then(|s| s.split_once('\n')) else {
            let file = Self::parse(yaml)?;
            return Ok((file.clone(), file));
        };
        let base = Self::parse(base)?;
        let saved: BTreeMap<String, String> =
            serde_json::from_str(json).map_err(|e| DomainError::external("rollback tags", e))?;
        let tags: Vec<_> = saved
            .into_iter()
            .map(|(service, tag)| ImageTagOverride { service, tag })
            .collect();
        base.check_image_tags(&tags)?;
        let tagged = base.with_image_tags(&tags).into_owned();
        Ok((base, tagged))
    }

    /// All overrides must still fit when an update replaces the base file.
    pub fn check_image_tags(&self, tags: &[ImageTagOverride]) -> Result<(), DomainError> {
        let mut seen = BTreeSet::new();
        for item in tags {
            let name = item.service.as_str();
            if !valid_tag(&item.tag) {
                return Err(
                    DomainError::invalid("app_image_tag_invalid", "invalid Docker tag").with("service", name),
                );
            }
            if !seen.insert(name) {
                return Err(
                    DomainError::invalid("app_image_tag_twice", "only one tag per service")
                        .with("service", name),
                );
            }
            let Some(service) = self.section("services").and_then(|s| s.get(name)) else {
                return Err(
                    DomainError::invalid("app_service_unknown", "unknown service").with("service", name)
                );
            };
            if service.as_object().and_then(editable).is_none() {
                return Err(
                    DomainError::invalid("app_image_tag_unsupported", "no editable image tag")
                        .with("service", name),
                );
            }
        }
        Ok(())
    }

    /// Effective tag references for pulls, version checks and pinning. Do not
    /// apply existing pins here: an update must pull the tag before repinning.
    pub fn with_image_tags(&self, tags: &[ImageTagOverride]) -> Cow<'_, Self> {
        if tags.is_empty() {
            return Cow::Borrowed(self);
        }
        let mut file = self.clone();
        for (name, service) in file.services_mut() {
            if let Some(item) = tags.iter().find(|item| item.service == *name)
                && valid_tag(&item.tag)
                && let Some(mut image) = editable(service)
            {
                image.tag = Some(item.tag.clone());
                service.insert("image".into(), Value::String(image.to_string()));
            }
        }
        Cow::Owned(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(service: &str, tag: &str) -> ImageTagOverride {
        ImageTagOverride {
            service: service.into(),
            tag: tag.into(),
        }
    }

    #[test]
    fn changes_only_the_tag_preserving_registry_port_and_other_services() {
        let base =
            ComposeFile::parse("services:\n  a: {image: 'localhost:5000/web:v1'}\n  b: {image: db}").unwrap();
        let defaults = base.service_defaults(&[]);
        assert_eq!(defaults[0].image_tag.as_deref(), Some("v1"));
        assert_eq!(defaults[1].image_tag.as_deref(), Some("latest"));
        let tags = [choice("a", "_Next-1.0")];
        base.check_image_tags(&tags).unwrap();
        let file = base.with_image_tags(&tags);
        assert_eq!(file.images()[0].1.to_string(), "localhost:5000/web:_Next-1.0");
        assert_eq!(file.images()[1].1.to_string(), "db");
        assert_eq!(base.images()[0].1.to_string(), "localhost:5000/web:v1");
    }

    #[test]
    fn refuses_unknown_or_repeated_services_and_non_tag_input() {
        let base = ComposeFile::parse("services:\n  a: {image: web}").unwrap();
        for bad in [
            "",
            ".v",
            "-v",
            "two words",
            "$TAG",
            "img:tag",
            "x/y",
            "@sha256:a",
            "α",
            "a\n",
            &"v".repeat(129),
        ] {
            let tags = [choice("a", bad)];
            assert_eq!(
                base.check_image_tags(&tags).unwrap_err().code(),
                Some("app_image_tag_invalid")
            );
        }
        base.check_image_tags(&[choice("a", &"v".repeat(128))]).unwrap();
        assert_eq!(
            base.check_image_tags(&[choice("a", "v1"), choice("a", "v2")])
                .unwrap_err()
                .code(),
            Some("app_image_tag_twice")
        );
        assert_eq!(
            base.check_image_tags(&[choice("other", "v1")])
                .unwrap_err()
                .code(),
            Some("app_service_unknown")
        );
    }

    #[test]
    fn cannot_drop_a_digest_or_change_a_dynamic_or_missing_image() {
        let base = ComposeFile::parse(
            "services:\n  a: {image: 'web:v1@sha256:a'}\n  b: {image: 'web:${TAG:-secret}'}\n  c: {build: .}",
        )
        .unwrap();
        for s in base.service_defaults(&[]) {
            assert_eq!(s.image_tag, None);
            let tags = [choice(&s.service, "v2")];
            assert_eq!(
                base.check_image_tags(&tags).unwrap_err().code(),
                Some("app_image_tag_unsupported")
            );
            assert_eq!(base.with_image_tags(&tags).as_ref(), &base);
        }
    }
}
