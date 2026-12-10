//! Volumes: the external storage that shows up under `Volumes/` in the files
//! root, USB partitions and SMB/NFS remote mounts in one list. Sources for
//! imports (`docs/features/imports.md`).

mod space_probe;
mod volume;

pub use space_probe::{SpaceProbe, SpaceUsage};
pub use volume::{Volume, VolumeKind, relative_to_root};
