//! Image pulls of app jobs, with progress on the job and a summary in its log.

use std::sync::atomic::{AtomicU64, Ordering};

use lar_domain::DomainError;
use lar_domain::apps::{ComposeFile, ImageRef, JobLogLevel, JobPhase, PullProgress};

use super::{AppsRuntime, JobHandle};

/// The log notes an image's download each time it passes another quarter.
const LOGGED_STEPS: u64 = 4;

impl AppsRuntime {
    /// Pulls every image of `file`, reporting progress on `job`. Images are
    /// pulled one after the other; the engine also limits pulls server-wide.
    pub(super) async fn pull_all(&self, job: &JobHandle, file: &ComposeFile) -> Result<(), DomainError> {
        let mut images: Vec<ImageRef> = file.images().into_iter().map(|(_, image)| image).collect();
        images.dedup();
        self.pull(job, images).await
    }

    /// Pulls only the images of `file` that are not on the machine yet. An app
    /// taken over from another system keeps the exact images it ran with.
    pub(super) async fn pull_missing(&self, job: &JobHandle, file: &ComposeFile) -> Result<(), DomainError> {
        let mut images: Vec<ImageRef> = Vec::new();
        for (_, image) in file.images() {
            if !images.contains(&image) && !self.images.exists(&image).await? {
                images.push(image);
            }
        }
        if images.is_empty() {
            job.log(JobLogLevel::Info, "Every image is already on this machine");
        }
        self.pull(job, images).await
    }

    async fn pull(&self, job: &JobHandle, images: Vec<ImageRef>) -> Result<(), DomainError> {
        let steps = images.len();
        for (step, image) in images.iter().enumerate() {
            // The phase message goes to the log too: "downloading nginx:1 (1 of 2)".
            job.phase(
                JobPhase::Pulling,
                format!("downloading {image} ({} of {steps})", step + 1),
            );
            let total = AtomicU64::new(0);
            let logged = AtomicU64::new(0);
            let progress = |bytes: PullProgress| {
                job.pull_progress(step, steps, bytes);
                total.store(bytes.total, Ordering::Relaxed);
                if let Some(text) = quarter_note(&logged, bytes) {
                    job.log(JobLogLevel::Info, &format!("{image}: {text}"));
                }
            };
            if let Err(e) = self.images.pull(image, &progress).await {
                job.log(JobLogLevel::Error, &format!("Pulling {image} failed: {e}"));
                return Err(e);
            }
            let size = total.load(Ordering::Relaxed);
            let note = if size > 0 {
                format!("Pulled {image} ({})", size_text(size))
            } else {
                format!("Pulled {image} (nothing new to download)")
            };
            job.log(JobLogLevel::Info, &note);
        }
        Ok(())
    }
}

/// "50% of 45.2 MB" when the download passed a quarter it had not passed yet.
/// `logged` remembers the last quarter noted; totals grow as layers are found,
/// so the share is read against the total known now.
fn quarter_note(logged: &AtomicU64, bytes: PullProgress) -> Option<String> {
    if bytes.total == 0 {
        return None;
    }
    let reached = bytes.done.min(bytes.total) * LOGGED_STEPS / bytes.total;
    let before = logged.fetch_max(reached, Ordering::Relaxed);
    (reached > before && reached < LOGGED_STEPS)
        .then(|| format!("{}% of {}", reached * 100 / LOGGED_STEPS, size_text(bytes.total)))
}

/// Bytes in decimal units with one decimal: "45.2 MB".
pub(super) fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_people_write_them() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(45_200_000), "45.2 MB");
        assert_eq!(size_text(1_500_000_000), "1.5 GB");
    }

    #[test]
    fn each_quarter_is_noted_once() {
        let logged = AtomicU64::new(0);
        let at = |done| quarter_note(&logged, PullProgress { done, total: 100 });
        assert_eq!(at(10), None);
        assert_eq!(at(30).as_deref(), Some("25% of 100 B"));
        assert_eq!(at(40), None);
        assert_eq!(at(80).as_deref(), Some("75% of 100 B"));
        assert_eq!(at(100), None, "the finish line is its own note");
    }
}
