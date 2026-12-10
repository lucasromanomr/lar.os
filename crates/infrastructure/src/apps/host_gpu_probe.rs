//! Adapter: finds GPU device nodes under `/dev` and the NVIDIA runtime in Docker.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{GpuDevices, GpuProbe};

use super::BollardEngine;

/// Looks in `dev` (`/dev` in production) and asks Docker for its runtimes.
#[derive(Debug, Clone)]
pub struct HostGpuProbe {
    dev: PathBuf,
    engine: BollardEngine,
}

impl HostGpuProbe {
    /// Probes `dev` and the Docker of `engine`.
    pub fn new(dev: impl Into<PathBuf>, engine: BollardEngine) -> Self {
        Self {
            dev: dev.into(),
            engine,
        }
    }

    /// Whether Docker lists an `nvidia` runtime; no Docker means no.
    async fn nvidia(&self) -> bool {
        let Ok(docker) = self.engine.docker() else {
            return false;
        };
        match docker.info().await {
            Ok(info) => info.runtimes.is_some_and(|r| r.contains_key("nvidia")),
            Err(e) => {
                tracing::debug!(error = %e, "docker info failed while looking for a GPU");
                false
            }
        }
    }
}

#[async_trait]
impl GpuProbe for HostGpuProbe {
    async fn detect(&self) -> Result<GpuDevices, DomainError> {
        let dev = self.dev.clone();
        let mut found = tokio::task::spawn_blocking(move || scan(&dev))
            .await
            .map_err(|e| DomainError::external("gpu probe", e))?;
        found.nvidia = self.nvidia().await;
        Ok(found)
    }
}

/// Render nodes in `dev/dri`, V4L2 codec nodes (`video10` and up, where the
/// Raspberry Pi's decoders and encoders live; `video0`..`video9` are cameras
/// and capture cards) and media controllers, with the groups that own them.
pub(super) fn scan(dev: &Path) -> GpuDevices {
    let mut found = GpuDevices {
        render_nodes: names(&dev.join("dri"), |n| n.starts_with("renderD")),
        video_devices: names(dev, |n| {
            numbered(n, "video").is_some_and(|i| i >= 10) || numbered(n, "media").is_some()
        }),
        ..GpuDevices::default()
    };
    let mut groups: Vec<u32> = found
        .nodes()
        .filter_map(|node| std::fs::metadata(node).ok())
        .map(|meta| meta.gid())
        .filter(|gid| *gid != 0)
        .collect();
    groups.sort_unstable();
    groups.dedup();
    found.groups = groups;
    found
}

/// Full paths of the entries of `dir` whose name passes `keep`, sorted.
fn names(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_str().is_some_and(&keep))
        .map(|e| e.path().to_string_lossy().into_owned())
        .collect();
    out.sort_by_cached_key(|p| natural(p));
    out
}

/// `video12` → `Some(12)` for prefix `video`.
fn numbered(name: &str, prefix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?.parse().ok()
}

/// Sorts `video9` before `video10`.
fn natural(path: &str) -> (String, u32) {
    let digits = path.len() - path.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (head, tail) = path.split_at(path.len() - digits);
    (head.to_owned(), tail.parse().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_render_and_codec_nodes() {
        let dir = tempfile::tempdir().unwrap();
        let dev = dir.path();
        std::fs::create_dir(dev.join("dri")).unwrap();
        for name in [
            "dri/renderD128",
            "dri/card0",
            "dri/by-path",
            "video0",
            "video10",
            "video11",
            "video19",
            "video9",
            "media0",
            "media1",
            "mediax",
            "null",
        ] {
            std::fs::write(dev.join(name), "").unwrap();
        }
        let found = scan(dev);
        let short = |list: &[String]| {
            list.iter()
                .map(|p| {
                    p.strip_prefix(&dev.to_string_lossy().into_owned())
                        .unwrap_or(p)
                        .to_owned()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(short(&found.render_nodes), ["/dri/renderD128"]);
        assert_eq!(
            short(&found.video_devices),
            ["/media0", "/media1", "/video10", "/video11", "/video19"]
        );
        assert!(found.any() && !found.nvidia);
        // Files made by this test belong to the user running it; root's group 0 is left out.
        let gid = std::fs::metadata(dev.join("video10")).unwrap().gid();
        assert_eq!(found.groups, if gid == 0 { vec![] } else { vec![gid] });
    }

    #[test]
    fn nothing_found_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(scan(dir.path()), GpuDevices::default());
        assert_eq!(scan(&dir.path().join("missing")), GpuDevices::default());
    }
}
