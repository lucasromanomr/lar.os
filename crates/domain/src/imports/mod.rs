//! Imports: copy or move photos, videos or any files from a volume (camera
//! card, phone, USB stick) into the files root, one background job at a time.
//!
//! The pure parts live here: request rules, the media filter, the planner that
//! turns scanned files into copy operations, and the job state. See
//! `docs/features/imports.md`.

mod cancel;
mod import_files;
mod job;
mod job_store;
mod media;
mod plan;
mod progress_hub;
mod queue;
mod request;
mod year_month;

pub use cancel::CancelSignal;
pub use import_files::{ImportFiles, Transfer};
pub use job::{ImportJob, ImportJobId, ImportProgress, JobStatus, MAX_ERRORS};
pub use job_store::{ImportJobStore, KEPT_JOBS};
pub use media::is_media;
pub use plan::{CopyOp, SourceFile, numbered, plan};
pub use progress_hub::{ImportProgressHub, JobStream};
pub use queue::ImportQueue;
pub use request::{ImportFilter, ImportMode, ImportRequest, Organize};
pub use year_month::YearMonth;
