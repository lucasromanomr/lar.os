use std::path::{Path, PathBuf};

/// A mount of one of an app's containers, as Docker reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppMount {
    /// A host folder or file bound into the container.
    Bind { source: PathBuf },
    /// A named Docker volume and where its data lives on the host.
    Volume { name: String, mountpoint: PathBuf },
}

/// What of an app's mounts a backup copies, and what it leaves out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MountSelection {
    pub include: Vec<PathBuf>,
    /// Bind mounts outside the apps data folder (media libraries, system files).
    pub skipped: Vec<PathBuf>,
}

/// Picks the paths an app's backup copies: named volumes always, bind mounts
/// strictly inside `apps_data` (`<files root>/AppData`), never the apps data
/// folder itself (that would copy every app). A path inside another chosen
/// path is dropped, and every path appears once.
pub fn select_mounts(mounts: &[AppMount], apps_data: &Path) -> MountSelection {
    let mut picked = Vec::new();
    let mut skipped = Vec::new();
    for mount in mounts {
        match mount {
            AppMount::Volume { mountpoint, .. } => picked.push(mountpoint.clone()),
            AppMount::Bind { source } if source.starts_with(apps_data) && source != apps_data => {
                picked.push(source.clone());
            }
            AppMount::Bind { source } => skipped.push(source.clone()),
        }
    }
    picked.sort();
    picked.dedup();
    let include = picked
        .iter()
        .filter(|p| !picked.iter().any(|outer| outer != *p && p.starts_with(outer)))
        .cloned()
        .collect();
    skipped.sort();
    skipped.dedup();
    MountSelection { include, skipped }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(p: &str) -> AppMount {
        AppMount::Bind { source: p.into() }
    }

    #[test]
    fn copies_app_data_and_volumes_only() {
        let mounts = [
            bind("/DATA/AppData/jf/config"),
            bind("/DATA/AppData/jf/config/cache"),
            bind("/DATA/AppData/jf/config"),
            bind("/DATA/Media"),
            bind("/DATA/AppData"),
            bind("/DATA/AppDataX/y"),
            bind("/var/run/docker.sock"),
            AppMount::Volume {
                name: "lar-jf_db".into(),
                mountpoint: "/var/lib/docker/volumes/lar-jf_db/_data".into(),
            },
        ];
        let s = select_mounts(&mounts, Path::new("/DATA/AppData"));
        assert_eq!(
            s.include,
            vec![
                PathBuf::from("/DATA/AppData/jf/config"),
                PathBuf::from("/var/lib/docker/volumes/lar-jf_db/_data")
            ]
        );
        assert_eq!(
            s.skipped,
            vec![
                PathBuf::from("/DATA/AppData"),
                PathBuf::from("/DATA/AppDataX/y"),
                PathBuf::from("/DATA/Media"),
                PathBuf::from("/var/run/docker.sock")
            ]
        );
    }
}
