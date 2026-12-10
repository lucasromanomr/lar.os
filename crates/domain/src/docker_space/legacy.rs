//! The old system's stacks (Home io, CasaOS and relatives): never cleaned.
//!
//! The migration parks the old system's containers under a marked name
//! (`migration::is_parked`); everything else is recognised by name or label.

use std::collections::BTreeSet;

use super::{DockerContainer, DockerVolume};
use crate::migration::is_parked;

/// Names of home-server systems whose leftovers LarOS keeps, written without
/// separators so `home-io`, `Home_IO` and `homeio` all match.
const LEGACY_WORDS: [&str; 4] = ["homeio", "casaos", "zimaos", "umbrel"];

/// Whether `text` names one of the old systems, in any case and with any
/// `-`, `_`, `.` or space between the letters.
pub fn mentions_legacy(text: &str) -> bool {
    let squashed: String = text
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | '.' | ' '))
        .flat_map(char::to_lowercase)
        .collect();
    LEGACY_WORDS.iter().any(|w| squashed.contains(w))
}

/// Whether a container belongs to the old system.
pub(super) fn is_legacy_container(c: &DockerContainer) -> bool {
    is_parked(&c.name)
        || mentions_legacy(&c.name)
        || c.labels
            .iter()
            .any(|(k, v)| mentions_legacy(k) || mentions_legacy(v))
}

/// Whether a volume belongs to the old system, by its own name and labels or
/// because its project is one of the old system's.
pub(super) fn is_legacy_volume(v: &DockerVolume, legacy_projects: &BTreeSet<String>) -> bool {
    mentions_legacy(&v.name)
        || v.labels
            .iter()
            .any(|(k, val)| mentions_legacy(k) || mentions_legacy(val))
        || v.project().is_some_and(|p| legacy_projects.contains(p))
}

/// Compose projects of the old system: any project with a legacy container
/// (parked ones included), or whose name mentions it.
pub(super) fn legacy_projects(containers: &[DockerContainer]) -> BTreeSet<String> {
    containers
        .iter()
        .filter_map(|c| {
            let project = c.project()?;
            (is_legacy_container(c) || mentions_legacy(project)).then(|| project.to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_the_old_systems_in_any_spelling() {
        for yes in [
            "homeio",
            "Home-IO_data",
            "/var/lib/casaos/apps/x",
            "ZimaOS",
            "umbrel-app",
            "home.io",
        ] {
            assert!(mentions_legacy(yes), "{yes}");
        }
        for no in ["home", "jellyfin", "lar-immich", "casa", "io"] {
            assert!(!mentions_legacy(no), "{no}");
        }
    }
}
