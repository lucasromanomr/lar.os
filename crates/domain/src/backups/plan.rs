use std::time::SystemTime;

use super::{BackupPassword, BackupSchedule, RestoreTest, Retention};
use crate::DomainError;
use crate::apps::AppId;
use crate::files::RelativePath;

/// Row id of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlanId(pub i64);

/// Which installed apps a plan copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppSelection {
    /// Every app installed when the run starts, new ones included.
    All,
    /// Only these; an id no longer installed is passed over.
    Only(Vec<AppId>),
}

impl AppSelection {
    /// Whether the app is part of the plan.
    pub fn includes(&self, id: &AppId) -> bool {
        match self {
            Self::All => true,
            Self::Only(ids) => ids.contains(id),
        }
    }
}

/// The source selection for a plan. Legacy preserves plans created before profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackupProfile {
    #[default]
    Legacy,
    System,
    AppSettings,
    Full,
    Custom,
}

impl BackupProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::System => "system",
            Self::AppSettings => "appSettings",
            Self::Full => "full",
            Self::Custom => "custom",
        }
    }
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "legacy" => Ok(Self::Legacy),
            "system" => Ok(Self::System),
            "appSettings" => Ok(Self::AppSettings),
            "full" => Ok(Self::Full),
            "custom" => Ok(Self::Custom),
            _ => Err(DomainError::Invalid("invalid backup profile".into())),
        }
    }
}

/// What a plan copies and keeps; everything but its folder and password,
/// which are fixed once the repository exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanSettings {
    /// Source profile; legacy keeps the original API semantics.
    pub profile: BackupProfile,
    pub name: String,
    /// Whether the LarOS settings are copied.
    pub system: bool,
    pub apps: AppSelection,
    /// Folders of Files copied as items of their own.
    pub folders: Vec<RelativePath>,
    pub retention: Retention,
    /// Stop a running app while its data is copied, so its databases are at rest.
    pub stop_apps: bool,
    /// When the plan runs by itself.
    pub schedule: BackupSchedule,
    /// Test once a month that the copies can be restored.
    pub restore_test: bool,
}

impl PlanSettings {
    pub const MAX_FOLDERS: usize = 20;
    pub const MAX_NAME: usize = 64;

    /// A short name, at most 20 distinct folders, at least something to copy,
    /// and no folder that overlaps `destination`.
    pub fn check(&self, destination: &RelativePath) -> Result<(), DomainError> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > Self::MAX_NAME || name.chars().any(char::is_control) {
            return Err(DomainError::invalid(
                "backup_name_invalid",
                "the plan name must have 1 to 64 characters",
            )
            .with("max", Self::MAX_NAME));
        }
        if self.folders.len() > Self::MAX_FOLDERS {
            return Err(
                DomainError::invalid("backup_too_many_folders", "a plan copies at most 20 folders")
                    .with("max", Self::MAX_FOLDERS),
            );
        }
        let nothing = matches!(self.profile, BackupProfile::Legacy | BackupProfile::Custom)
            && !self.system
            && self.folders.is_empty()
            && self.apps == AppSelection::Only(Vec::new());
        if nothing {
            return Err(DomainError::invalid(
                "backup_plan_empty",
                "the plan copies nothing",
            ));
        }
        if let Some(folder) = self.folders.iter().find(|f| overlaps(f, destination)) {
            return Err(DomainError::invalid(
                "backup_folder_overlaps_destination",
                format!("{folder} overlaps the backup folder"),
            )
            .with("folder", folder));
        }
        Ok(())
    }
}

/// One path holds the other (or they are the same).
fn overlaps(a: &RelativePath, b: &RelativePath) -> bool {
    let inside = |inner: &RelativePath, outer: &RelativePath| {
        outer.is_root() || inner == outer || inner.as_str().starts_with(&format!("{}/", outer.as_str()))
    };
    inside(a, b) || inside(b, a)
}

/// A plan as the user creates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPlan {
    pub settings: PlanSettings,
    /// The folder of Files that holds (or will hold) the repository.
    pub folder: RelativePath,
    pub password: BackupPassword,
}

impl NewPlan {
    /// The settings' rules, and a destination below the files root itself.
    pub fn check(&self) -> Result<(), DomainError> {
        if self.folder.is_root() {
            return Err(DomainError::invalid(
                "backup_folder_is_root",
                "pick a folder inside Files for the copies",
            ));
        }
        self.settings.check(&self.folder)
    }
}

/// A saved plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupPlan {
    pub id: PlanId,
    pub settings: PlanSettings,
    pub folder: RelativePath,
    pub password: BackupPassword,
    pub created_at: SystemTime,
    /// When the schedule was set: scheduled moments before it are not owed.
    pub schedule_since: SystemTime,
    /// The newest restore test, if any ran.
    pub last_test: Option<RestoreTest>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(p: &str) -> RelativePath {
        RelativePath::parse(p).unwrap()
    }

    fn settings(folders: &[&str]) -> PlanSettings {
        PlanSettings {
            profile: BackupProfile::Legacy,
            name: "Daily".into(),
            system: true,
            apps: AppSelection::All,
            folders: folders.iter().map(|f| rel(f)).collect(),
            retention: Retention::default(),
            stop_apps: true,
            schedule: BackupSchedule::default(),
            restore_test: true,
        }
    }

    #[test]
    fn folders_never_overlap_the_destination() {
        let dest = rel("Volumes/Disk/Backups");
        for bad in ["Volumes", "Volumes/Disk/Backups", "Volumes/Disk/Backups/x", ""] {
            let err = settings(&[bad]).check(&dest).unwrap_err();
            assert_eq!(err.code(), Some("backup_folder_overlaps_destination"), "{bad}");
        }
        assert!(
            settings(&["Volumes/Disk/Backup", "Documents"])
                .check(&dest)
                .is_ok()
        );
    }

    #[test]
    fn a_plan_copies_something() {
        let mut s = settings(&[]);
        s.system = false;
        s.apps = AppSelection::Only(Vec::new());
        assert_eq!(s.check(&rel("B")).unwrap_err().code(), Some("backup_plan_empty"));
    }

    #[test]
    fn names_are_short() {
        let mut s = settings(&[]);
        s.name = " ".into();
        assert_eq!(
            s.check(&rel("B")).unwrap_err().code(),
            Some("backup_name_invalid")
        );
    }

    #[test]
    fn the_root_is_no_destination() {
        let plan = NewPlan {
            settings: settings(&[]),
            folder: RelativePath::root(),
            password: BackupPassword::parse("twelve chars").unwrap(),
        };
        assert_eq!(plan.check().unwrap_err().code(), Some("backup_folder_is_root"));
    }
}
