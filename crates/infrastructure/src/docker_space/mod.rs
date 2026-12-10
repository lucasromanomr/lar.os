//! Adapters of the Docker space feature: Docker's disk usage and removals
//! through the Engine API, and the weekly cleanup's switch in SQLite.

mod bollard_docker_space;
mod docker_space_convert;
mod sqlite_auto_clean_store;

pub use sqlite_auto_clean_store::SqliteAutoCleanStore;
