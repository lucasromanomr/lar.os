use std::fmt;

use crate::apps::AppId;
use crate::files::RelativePath;

const SYSTEM_TAG: &str = "lar-system";
const APP_PREFIX: &str = "lar-app=";
const FOLDER_PREFIX: &str = "lar-folder=";

/// What one snapshot holds. Its restic tag names it, so items can be listed,
/// thinned and restored on their own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Subject {
    /// The LarOS data folder with a copy of the database.
    System,
    /// One app: its folder, data folders and named volumes.
    App(AppId),
    /// A pre-update copy. Only the app recovery flow can replace live data.
    AppUpdate(AppId),
    /// Managed app configuration without its data.
    AppSettings(AppId),
    /// The app inventory, used for an error when apps cannot be listed.
    AppList,
    /// Local user files (excluding mounts, app data and backup destinations).
    Files,
    /// A folder of Files.
    Folder(RelativePath),
}

impl Subject {
    /// The restic tag. restic splits `--tag` values on commas, so a folder's
    /// `%` and `,` are percent-encoded.
    pub fn tag(&self) -> String {
        match self {
            Self::System => SYSTEM_TAG.to_owned(),
            Self::AppList => "lar-app-list".to_owned(),
            Self::Files => "lar-files".to_owned(),
            Self::App(id) => format!("{APP_PREFIX}{id}"),
            Self::AppUpdate(id) => format!("lar-app-update={id}"),
            Self::AppSettings(id) => format!("lar-app-settings={id}"),
            Self::Folder(path) => {
                let encoded = path.as_str().replace('%', "%25").replace(',', "%2C");
                format!("{FOLDER_PREFIX}{encoded}")
            }
        }
    }

    /// The subject a tag names; `None` for tags LarOS did not write.
    pub fn from_tag(tag: &str) -> Option<Self> {
        if tag == SYSTEM_TAG {
            return Some(Self::System);
        }
        if tag == "lar-app-list" {
            return Some(Self::AppList);
        }
        if tag == "lar-files" {
            return Some(Self::Files);
        }
        if let Some(id) = tag.strip_prefix("lar-app-update=") {
            return AppId::parse(id).ok().map(Self::AppUpdate);
        }
        if let Some(id) = tag.strip_prefix("lar-app-settings=") {
            return AppId::parse(id).ok().map(Self::AppSettings);
        }
        if let Some(id) = tag.strip_prefix(APP_PREFIX) {
            return AppId::parse(id).ok().map(Self::App);
        }
        let encoded = tag.strip_prefix(FOLDER_PREFIX)?;
        let decoded = encoded.replace("%2C", ",").replace("%25", "%");
        RelativePath::parse(&decoded)
            .ok()
            .filter(|p| !p.is_root())
            .map(Self::Folder)
    }
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System => f.write_str("LarOS"),
            Self::AppList => f.write_str("Apps"),
            Self::Files => f.write_str("Files"),
            Self::App(id) | Self::AppUpdate(id) | Self::AppSettings(id) => f.write_str(id.as_str()),
            Self::Folder(path) => f.write_str(path.name().unwrap_or("Files")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_round_trip() {
        let subjects = [
            Subject::System,
            Subject::App(AppId::parse("home-assistant").unwrap()),
            Subject::AppUpdate(AppId::parse("web").unwrap()),
            Subject::AppSettings(AppId::parse("home-assistant").unwrap()),
            Subject::Files,
            Subject::Folder(RelativePath::parse("Docs/a,b 100%").unwrap()),
        ];
        for s in subjects {
            assert!(!s.tag().contains(','));
            assert_eq!(Subject::from_tag(&s.tag()), Some(s));
        }
    }

    #[test]
    fn ignores_foreign_tags() {
        assert_eq!(Subject::from_tag("daily"), None);
        assert_eq!(Subject::from_tag("lar-app=Bad Id"), None);
        assert_eq!(Subject::from_tag("lar-folder="), None);
    }
}
