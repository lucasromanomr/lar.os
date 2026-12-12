//! The package contract of a release: which files belong to this processor
//! and how their checksum file reads.

use super::{Release, UpdateError, Version};
use crate::DomainError;

/// The package name's processor part for Rust's `std::env::consts::ARCH`,
/// or `None` for a processor LarOS does not ship.
pub fn arch_name(rust_arch: &str) -> Option<&'static str> {
    match rust_arch {
        "aarch64" => Some("aarch64"),
        "x86_64" => Some("x86_64"),
        _ => None,
    }
}

/// A full-package patch for the installed version and processor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaRef {
    pub file_name: String,
    pub url: String,
    pub checksum_url: String,
}

/// Everything needed to fetch and unpack one release for one processor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRef {
    pub version: Version,
    /// `lar-<version>-<arch>.tar.gz`.
    pub file_name: String,
    /// `lar-<version>-<arch>`: the archive's only top folder.
    pub top_dir: String,
    pub archive_url: String,
    pub delta: Option<DeltaRef>,
    pub checksum_url: String,
}

impl PackageRef {
    /// Only a complete pair for this exact upgrade can supplement the mandatory archive.
    pub fn for_upgrade(release: &Release, arch: &str, current: &Version) -> Result<Self, DomainError> {
        let mut package = Self::for_release(release, arch)?;
        let name = format!("{}.from-{current}.zst", package.top_dir);
        let url = |file: &str| {
            release
                .assets
                .iter()
                .find(|asset| asset.name == file && asset.url.starts_with("https://"))
                .map(|asset| asset.url.clone())
        };
        if release.version > *current
            && arch_name(arch).is_some()
            && let (Some(url), Some(checksum_url)) = (url(&name), url(&format!("{name}.sha256")))
        {
            package.delta = Some(DeltaRef {
                file_name: name,
                url,
                checksum_url,
            });
        }
        Ok(package)
    }

    /// The archive and checksum of `release` for `arch`; both must be listed,
    /// over `https`.
    pub fn for_release(release: &Release, arch: &str) -> Result<Self, DomainError> {
        let top_dir = format!("lar-{}-{arch}", release.version);
        let file_name = format!("{top_dir}.tar.gz");
        let checksum_name = format!("{file_name}.sha256");
        let url_of = |name: &str| {
            release
                .assets
                .iter()
                .find(|a| a.name == name && a.url.starts_with("https://"))
                .map(|a| a.url.clone())
        };
        let (Some(archive_url), Some(checksum_url)) = (url_of(&file_name), url_of(&checksum_name)) else {
            return Err(UpdateError::package_missing(arch));
        };
        Ok(Self {
            version: release.version.clone(),
            file_name,
            top_dir,
            archive_url,
            delta: None,
            checksum_url,
        })
    }
}

/// The lowercase SHA-256 hex digest in a `sha256sum` line (`<hex>  <name>`,
/// or `<hex> *<name>`), which must name `file_name`.
pub fn parse_checksum(text: &str, file_name: &str) -> Result<String, DomainError> {
    let line = text.lines().next().unwrap_or_default().trim_end();
    let (hex, name) = line
        .split_once(' ')
        .ok_or_else(|| UpdateError::package_invalid("the checksum file has no file name"))?;
    let name = name.trim_start_matches(' ').trim_start_matches('*');
    if name != file_name {
        return Err(UpdateError::package_invalid(
            "the checksum file names another file",
        ));
    }
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(UpdateError::package_invalid(
            "the checksum is not a SHA-256 digest",
        ));
    }
    Ok(hex.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::super::ReleaseAsset;
    use super::super::release::tests::release;
    use super::*;

    const HEX: &str = "9F86D081884C7D659A2FEAA0C55AD015A3BF4F1B2B0B822CD15D6C15B0F00A08";

    fn with_assets(names: &[&str]) -> Release {
        let mut r = release("v0.2.0", false);
        r.assets = names
            .iter()
            .map(|n| ReleaseAsset {
                name: (*n).into(),
                url: format!("https://dl.test/{n}"),
            })
            .collect();
        r
    }

    #[test]
    fn maps_the_two_shipped_processors() {
        assert_eq!(arch_name("aarch64"), Some("aarch64"));
        assert_eq!(arch_name("x86_64"), Some("x86_64"));
        assert_eq!(arch_name("riscv64"), None);
    }

    #[test]
    fn finds_both_files_for_the_processor() {
        let r = with_assets(&[
            "lar-0.2.0-x86_64.tar.gz",
            "lar-0.2.0-aarch64.tar.gz",
            "lar-0.2.0-aarch64.tar.gz.sha256",
        ]);
        let p = PackageRef::for_release(&r, "aarch64").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.file_name, "lar-0.2.0-aarch64.tar.gz");
        assert_eq!(p.top_dir, "lar-0.2.0-aarch64");
        assert_eq!(p.checksum_url, "https://dl.test/lar-0.2.0-aarch64.tar.gz.sha256");
    }

    #[test]
    fn a_missing_file_or_plain_http_is_missing() {
        let r = with_assets(&["lar-0.2.0-x86_64.tar.gz"]);
        let err = PackageRef::for_release(&r, "x86_64").unwrap_err();
        assert_eq!(err.code(), Some("update_package_missing"));
        let mut r = with_assets(&["lar-0.2.0-x86_64.tar.gz", "lar-0.2.0-x86_64.tar.gz.sha256"]);
        r.assets[0].url = "http://dl.test/x".into();
        assert!(PackageRef::for_release(&r, "x86_64").is_err());
    }

    #[test]
    fn patch_requires_both_https_assets_for_the_exact_source_and_cpu() {
        let mut r = with_assets(&[
            "lar-0.2.0-x86_64.tar.gz",
            "lar-0.2.0-x86_64.tar.gz.sha256",
            "lar-0.2.0-x86_64.from-0.1.0.zst",
            "lar-0.2.0-x86_64.from-0.1.0.zst.sha256",
            "lar-0.2.0-aarch64.tar.gz",
            "lar-0.2.0-aarch64.tar.gz.sha256",
        ]);
        let available = |r: &Release, arch, from: &str| {
            PackageRef::for_upgrade(r, arch, &Version::parse(from).unwrap())
                .unwrap()
                .delta
                .is_some()
        };
        assert!(available(&r, "x86_64", "0.1.0"));
        assert!(!available(&r, "aarch64", "0.1.0"));
        assert!(!available(&r, "x86_64", "0.1.1"));
        r.assets[3].url = "http://example.test/patch".into();
        assert!(!available(&r, "x86_64", "0.1.0"));
        r.assets.remove(3);
        assert!(!available(&r, "x86_64", "0.1.0"));
    }

    #[test]
    fn reads_sha256sum_lines() {
        let name = "lar-0.2.0-aarch64.tar.gz";
        let want = HEX.to_ascii_lowercase();
        assert_eq!(
            parse_checksum(&format!("{HEX}  {name}\n"), name).ok(),
            Some(want.clone())
        );
        assert_eq!(parse_checksum(&format!("{HEX} *{name}"), name).ok(), Some(want));
    }

    #[test]
    fn refuses_odd_checksum_files() {
        let name = "lar-0.2.0-aarch64.tar.gz";
        for bad in [
            String::new(),
            HEX.to_owned(),
            format!("{HEX}  other.tar.gz"),
            format!("{}  {name}", &HEX[1..]),
            format!("{}g  {name}", &HEX[1..]),
        ] {
            let err = parse_checksum(&bad, name).unwrap_err();
            assert_eq!(err.code(), Some("update_package_invalid"), "{bad}");
        }
    }
}
