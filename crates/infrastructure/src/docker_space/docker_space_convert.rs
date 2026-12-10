//! Docker Engine API answers turned into the cleanup rules' inventory.

use std::collections::{BTreeMap, HashMap};

use bollard::models::{
    ContainerSummary, ContainerSummaryStateEnum, ImageSummary, SystemDataUsageResponse, Volume,
};
use lar_domain::docker_space::{BuildCache, ContainerRun, DockerContainer, DockerImage, DockerVolume};

/// Negative sizes mean "not computed" in the Engine API.
fn bytes(n: i64) -> Option<u64> {
    u64::try_from(n).ok()
}

pub(super) fn to_image(i: ImageSummary) -> DockerImage {
    DockerImage {
        id: i.id,
        // Old daemons answer `<none>:<none>` for an untagged image.
        tags: i
            .repo_tags
            .into_iter()
            .filter(|t| !t.starts_with("<none>"))
            .collect(),
        digests: i
            .repo_digests
            .into_iter()
            .filter(|d| !d.starts_with("<none>"))
            .collect(),
        size: bytes(i.size).unwrap_or(0),
        shared_size: bytes(i.shared_size),
    }
}

/// `None` for a summary without an id, which Docker never sends.
pub(super) fn to_container(c: ContainerSummary) -> Option<DockerContainer> {
    let run = match c.state {
        Some(
            ContainerSummaryStateEnum::EXITED
            | ContainerSummaryStateEnum::CREATED
            | ContainerSummaryStateEnum::DEAD
            | ContainerSummaryStateEnum::STOPPED,
        ) => ContainerRun::Stopped,
        // Unknown states count as active: never removed.
        _ => ContainerRun::Active,
    };
    let volumes = c
        .mounts
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.typ.as_deref() == Some("volume"))
        .filter_map(|m| m.name)
        .collect();
    Some(DockerContainer {
        id: c.id?,
        name: c
            .names
            .and_then(|n| n.into_iter().next())
            .map(|n| n.trim_start_matches('/').to_owned())
            .unwrap_or_default(),
        image_id: c.image_id.unwrap_or_default(),
        run,
        size: c.size_rw.and_then(bytes).unwrap_or(0),
        labels: c.labels.unwrap_or_default().into_iter().collect(),
        volumes,
    })
}

pub(super) fn to_volume(v: Volume, sizes: &HashMap<String, u64>) -> DockerVolume {
    let size = v
        .usage_data
        .and_then(|u| bytes(u.size))
        .or_else(|| sizes.get(&v.name).copied());
    DockerVolume {
        labels: v.labels.into_iter().collect::<BTreeMap<_, _>>(),
        size,
        name: v.name,
    }
}

/// Volume sizes by name from the disk-usage report. Daemons older than API
/// 1.52 answer in a format this client does not read: no sizes then.
pub(super) fn volume_sizes(df: &SystemDataUsageResponse) -> HashMap<String, u64> {
    let items = df.volume_usage.as_ref().and_then(|v| v.items.as_ref());
    items
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let name = item.get("Name")?.as_str()?.to_owned();
            let size = bytes(item.get("UsageData")?.get("Size")?.as_i64()?)?;
            Some((name, size))
        })
        .collect()
}

pub(super) fn build_cache(df: &SystemDataUsageResponse) -> BuildCache {
    let Some(cache) = df.build_cache_usage.as_ref() else {
        return BuildCache::default();
    };
    let get = |n: Option<i64>| n.and_then(bytes).unwrap_or(0);
    BuildCache {
        count: get(cache.total_count),
        size: get(cache.total_size),
        reclaimable: get(cache.reclaimable),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn json<T: serde::de::DeserializeOwned>(v: serde_json::Value) -> T {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn images_lose_placeholder_names_and_unknown_sizes() {
        let image = to_image(json(serde_json::json!({
            "Id": "sha256:aa", "ParentId": "", "RepoTags": ["<none>:<none>"],
            "RepoDigests": ["<none>@<none>"], "Created": 1, "Size": 300, "SharedSize": -1,
            "Labels": {}, "Containers": -1
        })));
        assert!(image.tags.is_empty() && image.digests.is_empty());
        assert_eq!((image.size, image.shared_size), (300, None));
    }

    #[test]
    fn containers_keep_their_state_labels_and_volumes() {
        let c = to_container(json(serde_json::json!({
            "Id": "c1", "Names": ["/web"], "ImageID": "sha256:aa", "State": "exited", "SizeRw": 12,
            "Labels": {"com.docker.compose.project": "blog"},
            "Mounts": [{"Type": "volume", "Name": "blog_data"}, {"Type": "bind", "Source": "/srv"}]
        })))
        .unwrap();
        assert_eq!(
            (c.name.as_str(), c.run, c.size),
            ("web", ContainerRun::Stopped, 12)
        );
        assert_eq!(c.project(), Some("blog"));
        assert_eq!(c.volumes, ["blog_data"]);
        let running = to_container(json(serde_json::json!({"Id": "c2", "State": "paused"}))).unwrap();
        assert_eq!(running.run, ContainerRun::Active);
    }

    #[test]
    fn reads_volume_sizes_and_build_cache_from_the_usage_report() {
        let df: SystemDataUsageResponse = json(serde_json::json!({
            "VolumeUsage": {"Items": [{"Name": "v1", "Labels": null, "UsageData": {"RefCount": 0, "Size": 2048}}]},
            "BuildCacheUsage": {"TotalCount": 3, "TotalSize": 900, "Reclaimable": 600}
        }));
        let sizes = volume_sizes(&df);
        assert_eq!(sizes["v1"], 2048);
        let volume = to_volume(
            json(serde_json::json!({
                "Name": "v1", "Driver": "local", "Mountpoint": "/x", "Scope": "local", "Labels": {"a": "b"}, "Options": {}
            })),
            &sizes,
        );
        assert_eq!((volume.size, volume.labels.len()), (Some(2048), 1));
        assert_eq!(
            build_cache(&df),
            BuildCache {
                count: 3,
                size: 900,
                reclaimable: 600
            }
        );
        // An old daemon's report reads as unknown sizes, not an error.
        let old: SystemDataUsageResponse = json(serde_json::json!({"LayersSize": 1, "Volumes": []}));
        assert!(volume_sizes(&old).is_empty());
        assert_eq!(build_cache(&old), BuildCache::default());
    }
}
