//! Backup plan scope, retention and schedule. Keep omissions compatible with older clients.

use super::schedule_dto::BackupScheduleDto;
use lar_domain::{
    DomainError,
    apps::AppId,
    backups::{AppSelection, BackupProfile, PlanSettings, Retention},
    files::RelativePath,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many copies of each item are kept.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RetentionDto {
    pub last: u16,
    pub daily: u16,
    pub weekly: u16,
    pub monthly: u16,
}

/// What a plan copies and keeps (all of a plan but its folder and password).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanSettingsDto {
    /// Optional for clients that use the original selection fields.
    #[serde(default)]
    #[ts(optional)]
    pub profile: Option<String>,
    pub name: String,
    /// Copy the LarOS settings.
    pub system: bool,
    /// Copy every installed app; `apps` is ignored then.
    pub all_apps: bool,
    pub apps: Vec<String>,
    /// Folders of Files copied as items of their own.
    pub folders: Vec<String>,
    pub retention: RetentionDto,
    /// Stop a running app while its data is copied.
    pub stop_apps: bool,
    pub schedule: BackupScheduleDto,
    /// Test once a month that the copies can be restored.
    pub restore_test: bool,
}

impl PlanSettingsDto {
    pub(super) fn parse(self) -> Result<PlanSettings, DomainError> {
        let r = self.retention;
        Ok(PlanSettings {
            profile: BackupProfile::parse(self.profile.as_deref().unwrap_or("legacy"))?,
            name: self.name,
            system: self.system,
            apps: if self.all_apps {
                AppSelection::All
            } else {
                AppSelection::Only(
                    self.apps
                        .iter()
                        .map(|a| AppId::parse(a))
                        .collect::<Result<_, _>>()?,
                )
            },
            folders: self
                .folders
                .iter()
                .map(|f| RelativePath::parse(f))
                .collect::<Result<_, _>>()?,
            retention: Retention::new(r.last, r.daily, r.weekly, r.monthly)?,
            stop_apps: self.stop_apps,
            schedule: self.schedule.parse()?,
            restore_test: self.restore_test,
        })
    }
}

impl From<PlanSettings> for PlanSettingsDto {
    fn from(s: PlanSettings) -> Self {
        let (all_apps, apps) = match s.apps {
            AppSelection::All => (true, Vec::new()),
            AppSelection::Only(ids) => (false, ids.iter().map(|i| i.as_str().to_owned()).collect()),
        };
        let r = s.retention;
        Self {
            profile: Some(s.profile.as_str().to_owned()),
            name: s.name,
            system: s.system,
            all_apps,
            apps,
            folders: s.folders.iter().map(ToString::to_string).collect(),
            retention: RetentionDto {
                last: r.last,
                daily: r.daily,
                weekly: r.weekly,
                monthly: r.monthly,
            },
            stop_apps: s.stop_apps,
            schedule: s.schedule.into(),
            restore_test: s.restore_test,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn old_settings_without_profile_keep_legacy_behavior() {
        let dto: PlanSettingsDto = serde_json::from_value(json!({
            "name": "Old", "system": true, "allApps": false, "apps": [], "folders": [],
            "retention": {"last": 1, "daily": 0, "weekly": 0, "monthly": 0},
            "stopApps": true, "restoreTest": true,
            "schedule": {"enabled": false, "repeat": "daily", "time": "03:00"}
        }))
        .unwrap();
        assert_eq!(dto.parse().unwrap().profile, BackupProfile::Legacy);
    }
}
