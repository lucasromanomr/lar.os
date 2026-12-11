//! Tests for [`super`]: version in use and pins.

use std::collections::BTreeMap;

use super::*;

fn local(digests: &[&str], version: Option<&str>) -> LocalImage {
    LocalImage {
        repo_digests: digests.iter().map(|d| (*d).to_owned()).collect(),
        version: version.map(Into::into),
        created: None,
        user: None,
    }
}

#[test]
fn prefers_the_image_label() {
    let image = ImageRef::parse("ghcr.io/a/app:latest");
    let l = local(&["ghcr.io/a/app@sha256:0123456789abcdef"], Some("1.2.3"));
    let s = ServiceImage::running("app", &image, Some(&l), false);
    assert_eq!(s.current_version, "1.2.3");
    assert_eq!(s.current_digest.as_deref(), Some("sha256:01234567"));
    assert!(s.moving && !s.pinned);
}

#[test]
fn falls_back_to_a_fixed_tag_then_the_digest() {
    let l = local(&["nginx@sha256:aabbccddeeff0011"], None);
    let fixed = ServiceImage::running("web", &ImageRef::parse("nginx:1.27"), Some(&l), false);
    assert_eq!(fixed.current_version, "1.27");
    let moving = ServiceImage::running("web", &ImageRef::parse("nginx"), Some(&l), false);
    assert_eq!(moving.current_version, "sha256:aabbccdd");
    let built_here = ServiceImage::running("web", &ImageRef::parse("mine"), Some(&local(&[], None)), false);
    assert_eq!(built_here.current_version, "latest");
}

#[test]
fn picks_the_digest_of_the_named_repository() {
    let l = local(
        &[
            "other/x@sha256:11",
            "public.ecr.aws/docker/library/nginx@sha256:22",
        ],
        None,
    );
    assert_eq!(
        l.digest("public.ecr.aws/docker/library/nginx").as_deref(),
        Some("sha256:22")
    );
    assert_eq!(l.digest("docker.io/library/nginx").as_deref(), Some("sha256:11"));
    assert_eq!(
        local(&["library/nginx@sha256:33"], None)
            .digest("docker.io/library/nginx")
            .as_deref(),
        Some("sha256:33")
    );
}

#[test]
fn pins_apply_only_to_the_image_they_were_made_for() {
    let pins = BTreeMap::from([("web".to_owned(), ImageRef::parse("nginx:alpine@sha256:aa"))]);
    let policy = ImagePolicy::Pinned(pins);
    assert!(policy.is_pinned());
    assert!(policy.pin_for("web", &ImageRef::parse("nginx:alpine")).is_some());
    assert!(policy.pin_for("web", &ImageRef::parse("nginx:1.27")).is_none());
    assert!(policy.pin_for("db", &ImageRef::parse("nginx:alpine")).is_none());
    assert!(
        ImagePolicy::Follow
            .pin_for("web", &ImageRef::parse("nginx:alpine"))
            .is_none()
    );
}
