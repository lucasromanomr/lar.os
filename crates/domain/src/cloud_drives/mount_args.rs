use std::ffi::OsString;
use std::path::Path;

use crate::DomainError;

/// Name of the single remote inside each drive's rclone config file.
pub const RCLONE_REMOTE: &str = "lar";

/// Arguments of `rclone` that mount a drive in the foreground (rclone stays
/// attached so the Lar can supervise it):
///
/// - `--vfs-cache-mode writes`: files opened for writing are staged in the
///   cache folder and uploaded when closed, so ordinary programs (and Samba,
///   and apps) can write to the drive; reads stream straight from Google;
/// - the cache is capped (2 GiB, files older than a day dropped) so a big
///   copy cannot fill the SD card;
/// - `--allow-other`: the mount is made by root, and without it only root
///   could open it (apps in containers and Samba users could not);
/// - `--read-only` when the user asked for it.
///
/// Every path must be absolute, so none can be read as an option.
pub fn mount_args(
    config: &Path,
    cache_dir: &Path,
    mount_point: &Path,
    read_only: bool,
) -> Result<Vec<OsString>, DomainError> {
    for p in [config, cache_dir, mount_point] {
        if !p.is_absolute() {
            return Err(DomainError::Invalid(format!(
                "{} is not an absolute path",
                p.display()
            )));
        }
    }
    let mut args: Vec<OsString> = vec![
        "mount".into(),
        format!("{RCLONE_REMOTE}:").into(),
        mount_point.into(),
        "--config".into(),
        config.into(),
        "--cache-dir".into(),
        cache_dir.into(),
    ];
    args.extend(
        [
            "--vfs-cache-mode",
            "writes",
            "--vfs-cache-max-size",
            "2G",
            "--vfs-cache-max-age",
            "24h",
            "--dir-cache-time",
            "5m",
            "--allow-other",
            "--log-level",
            "NOTICE",
        ]
        .map(OsString::from),
    );
    if read_only {
        args.push("--read-only".into());
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_foreground_mount() {
        let args = mount_args(
            Path::new("/var/lib/lar/cloud-drives/1.conf"),
            Path::new("/var/lib/lar/cloud-drives/cache/1"),
            Path::new("/DATA/Volumes/-o allow_root"),
            true,
        )
        .unwrap();
        let args: Vec<_> = args.iter().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args[..3], ["mount", "lar:", "/DATA/Volumes/-o allow_root"]);
        assert!(args.windows(2).any(|w| w == ["--vfs-cache-mode", "writes"]));
        assert!(args.contains(&"--allow-other"));
        assert_eq!(args.last(), Some(&"--read-only"));
        assert!(!args.contains(&"--daemon"));
    }

    #[test]
    fn refuses_relative_paths() {
        assert!(mount_args(Path::new("a.conf"), Path::new("/c"), Path::new("/m"), false).is_err());
        assert!(mount_args(Path::new("/a.conf"), Path::new("/c"), Path::new("-m"), false).is_err());
    }
}
