//! Where ready images come from: Home Assistant OS from its latest GitHub release.

use lar_domain::DomainError;
use lar_domain::vms::{HostArch, ReadyImage};
use serde::Deserialize;

/// GitHub's latest-release endpoint for Home Assistant OS.
pub(super) const HAOS_LATEST: &str =
    "https://api.github.com/repos/home-assistant/operating-system/releases/latest";

#[derive(Debug, Deserialize)]
pub(super) struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// The release file for `arch`: the generic arm64 build, or the `ova` build
/// that is the x86-64 KVM image. Both are qcow2 compressed with xz.
fn asset_name(image: ReadyImage, arch: &HostArch, tag: &str) -> Option<String> {
    match (image, arch) {
        (ReadyImage::HomeAssistant, HostArch::Aarch64) => {
            Some(format!("haos_generic-aarch64-{tag}.qcow2.xz"))
        }
        (ReadyImage::HomeAssistant, HostArch::X86_64) => Some(format!("haos_ova-{tag}.qcow2.xz")),
        (_, HostArch::Other(_)) => None,
    }
}

/// The download URL of `image` for `arch` in `release`. Only github.com
/// download links are taken, so a strange answer cannot send LarOS elsewhere.
pub(super) fn pick(release: &Release, image: ReadyImage, arch: &HostArch) -> Result<String, DomainError> {
    let missing = || {
        DomainError::unavailable_rule("vm_image_unavailable", "no image for this processor")
            .with("arch", arch.name())
    };
    let name = asset_name(image, arch, &release.tag_name).ok_or_else(missing)?;
    release
        .assets
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.browser_download_url.clone())
        .filter(|url| url.starts_with("https://github.com/"))
        .ok_or_else(missing)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const RELEASE: &str = r#"{"tag_name":"17.0","assets":[
      {"name":"haos_generic-aarch64-17.0.qcow2.xz","browser_download_url":"https://github.com/home-assistant/operating-system/releases/download/17.0/haos_generic-aarch64-17.0.qcow2.xz"},
      {"name":"haos_ova-17.0.qcow2.xz","browser_download_url":"https://evil.example/haos_ova-17.0.qcow2.xz"}
    ]}"#;

    #[test]
    fn picks_the_arm_build() {
        let release: Release = serde_json::from_str(RELEASE).unwrap();
        let url = pick(&release, ReadyImage::HomeAssistant, &HostArch::Aarch64).unwrap();
        assert!(url.ends_with("/17.0/haos_generic-aarch64-17.0.qcow2.xz"));
    }

    #[test]
    fn refuses_links_off_github_and_unknown_processors() {
        let release: Release = serde_json::from_str(RELEASE).unwrap();
        let e = pick(&release, ReadyImage::HomeAssistant, &HostArch::X86_64).unwrap_err();
        assert_eq!(e.code(), Some("vm_image_unavailable"));
        let e = pick(
            &release,
            ReadyImage::HomeAssistant,
            &HostArch::from_name("armv7l"),
        )
        .unwrap_err();
        assert_eq!(e.code(), Some("vm_image_unavailable"));
    }
}
