//! Pull progress: Docker reports bytes per layer; the LarOS shows one bar.

use std::collections::HashMap;

use bollard::models::CreateImageInfo;
use lar_domain::apps::PullProgress;

/// Bytes per layer of one image pull, summed for the progress bar.
#[derive(Debug, Default)]
pub(super) struct LayerProgress {
    layers: HashMap<String, (u64, u64)>,
}

impl LayerProgress {
    /// Takes one message of the pull stream; returns the new totals when they changed.
    pub(super) fn update(&mut self, info: &CreateImageInfo) -> Option<PullProgress> {
        let id = info.id.as_deref()?;
        let status = info.status.as_deref().unwrap_or_default();
        let entry = self.layers.entry(id.to_owned()).or_default();
        let before = *entry;
        match status {
            "Downloading" => {
                let detail = info.progress_detail.as_ref()?;
                let total = detail
                    .total
                    .and_then(|t| u64::try_from(t).ok())
                    .unwrap_or(entry.1);
                let current = detail
                    .current
                    .and_then(|c| u64::try_from(c).ok())
                    .unwrap_or(entry.0);
                *entry = (current.min(total.max(current)), total);
            }
            "Download complete" | "Pull complete" | "Already exists" => entry.0 = entry.1,
            _ => {}
        }
        (*entry != before).then(|| self.totals())
    }

    fn totals(&self) -> PullProgress {
        self.layers
            .values()
            .fold(PullProgress::default(), |acc, (done, total)| PullProgress {
                done: acc.done + done,
                total: acc.total + total,
            })
    }
}

#[cfg(test)]
mod tests {
    use bollard::models::ProgressDetail;

    use super::*;

    fn info(id: &str, status: &str, current: i64, total: i64) -> CreateImageInfo {
        CreateImageInfo {
            id: Some(id.into()),
            status: Some(status.into()),
            progress_detail: Some(ProgressDetail {
                current: Some(current),
                total: Some(total),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn sums_layers() {
        let mut p = LayerProgress::default();
        assert_eq!(
            p.update(&info("a", "Downloading", 10, 100)),
            Some(PullProgress { done: 10, total: 100 })
        );
        assert_eq!(
            p.update(&info("b", "Downloading", 5, 50)),
            Some(PullProgress { done: 15, total: 150 })
        );
        assert_eq!(
            p.update(&info("a", "Download complete", 0, 0)),
            Some(PullProgress {
                done: 105,
                total: 150
            })
        );
        assert_eq!(p.update(&info("a", "Extracting", 1, 100)), None);
        let no_id = CreateImageInfo {
            status: Some("Pulling from x".into()),
            ..Default::default()
        };
        assert_eq!(p.update(&no_id), None);
    }
}
