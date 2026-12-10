use std::path::Path;

use crate::files::RelativePath;

/// Where a volume comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeKind {
    /// A USB disk or SD card partition mounted by the disks feature.
    Usb,
    /// An SMB share mounted by the remote-mounts feature.
    Smb,
    /// An NFS export mounted by the remote-mounts feature.
    Nfs,
    /// Online storage (Google Drive) mounted by the cloud-drives feature.
    Cloud,
}

/// One entry of the volumes list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    /// Relative to the files root, e.g. `Volumes/Photos`.
    pub path: RelativePath,
    pub kind: VolumeKind,
    pub mounted: bool,
    /// Known only while mounted.
    pub total_bytes: Option<u64>,
    pub used_bytes: Option<u64>,
}

/// `mount_point` as a files path, when it lies strictly inside `files_root`
/// and every component is valid UTF-8.
pub fn relative_to_root(files_root: &Path, mount_point: &Path) -> Option<RelativePath> {
    let rest = mount_point.strip_prefix(files_root).ok()?;
    let text = rest.to_str()?;
    if text.is_empty() {
        return None;
    }
    RelativePath::parse(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_inside_the_root() {
        let root = Path::new("/DATA");
        assert_eq!(
            relative_to_root(root, Path::new("/DATA/Volumes/Photos"))
                .unwrap()
                .as_str(),
            "Volumes/Photos"
        );
        assert_eq!(relative_to_root(root, Path::new("/DATA")), None);
        assert_eq!(relative_to_root(root, Path::new("/media/usb")), None);
        assert_eq!(relative_to_root(root, Path::new("/DATAX/a")), None);
    }
}
