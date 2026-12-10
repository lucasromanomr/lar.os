use super::{FeatureKind, LeftoverKind, Snapshot, SourceKind};
use crate::auth::Username;

/// What Lar already has, which changes what can be brought over.
#[derive(Debug, Clone, Copy, Default)]
pub struct Target {
    pub has_account: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Files,
    Account,
    App,
    LooseContainer,
    Link,
    Share,
    NetworkMount,
    Timezone,
    Feature(FeatureKind),
    Leftover(LeftoverKind),
}

/// What happens to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Lar brings it over when the migration is applied.
    Import,
    /// Brought over by this run.
    Done,
    /// Stays where it is and keeps working.
    Keep,
    /// Lar does not have this feature yet; brought over once it does.
    Later,
    /// The user has to redo it by hand.
    Manual,
    /// Not brought over.
    Skip,
}

/// Why an item got its action; the interface turns it into text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    FilesStayInPlace,
    AccountExists,
    ExtraAccount,
    InvalidUsername,
    UnknownPasswordFormat,
    TwoFactorNotMigrated,
    ComposeMissing,
    WaitingForApps,
    KeepsRunning,
    WaitingForLinks,
    WaitingForShares,
    PasswordNeeded,
    WaitingForSettings,
    /// Lar does not have this feature yet; its secrets will have to be typed again.
    WaitingForFeature,
    NotInLar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanItem {
    pub kind: ItemKind,
    pub name: String,
    /// How many there are, for items that stand for a group (leftovers).
    pub count: Option<usize>,
    pub action: Action,
    pub note: Option<Note>,
}

/// The list shown before a migration is applied, one line per item of the old system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub source: SourceKind,
    pub items: Vec<PlanItem>,
}

impl MigrationPlan {
    pub fn build(source: SourceKind, snapshot: &Snapshot, target: Target) -> Self {
        let mut items = vec![item(ItemKind::Files, "", Action::Keep, Note::FilesStayInPlace)];

        for (i, account) in snapshot.accounts.iter().enumerate() {
            let (action, note) = if i > 0 {
                (Action::Skip, Some(Note::ExtraAccount))
            } else if target.has_account {
                (Action::Skip, Some(Note::AccountExists))
            } else if Username::parse(&account.username).is_err() {
                (Action::Manual, Some(Note::InvalidUsername))
            } else if account.password_hash.is_none() {
                (Action::Manual, Some(Note::UnknownPasswordFormat))
            } else {
                (Action::Import, None)
            };
            items.push(PlanItem {
                kind: ItemKind::Account,
                name: account.username.clone(),
                count: None,
                action,
                note,
            });
            if account.two_factor {
                items.push(item(
                    ItemKind::Account,
                    &account.username,
                    Action::Manual,
                    Note::TwoFactorNotMigrated,
                ));
            }
        }

        for app in &snapshot.apps {
            let (action, note) = match app.compose {
                None => (Action::Manual, Note::ComposeMissing),
                // shortcut: apps wait for the apps feature; adopting them is the next step.
                Some(_) => (Action::Later, Note::WaitingForApps),
            };
            items.push(item(ItemKind::App, &app.name, action, note));
        }
        for name in &snapshot.loose_containers {
            items.push(item(
                ItemKind::LooseContainer,
                name,
                Action::Keep,
                Note::KeepsRunning,
            ));
        }
        for link in &snapshot.links {
            items.push(item(
                ItemKind::Link,
                &link.name,
                Action::Later,
                Note::WaitingForLinks,
            ));
        }
        for share in &snapshot.shares {
            items.push(item(
                ItemKind::Share,
                &share.name,
                Action::Later,
                Note::WaitingForShares,
            ));
        }
        for mount in &snapshot.network_mounts {
            let name = format!("//{}/{}", mount.host, mount.share);
            items.push(item(
                ItemKind::NetworkMount,
                &name,
                Action::Manual,
                Note::PasswordNeeded,
            ));
        }
        if let Some(tz) = &snapshot.timezone {
            items.push(item(
                ItemKind::Timezone,
                tz,
                Action::Later,
                Note::WaitingForSettings,
            ));
        }
        for feature in &snapshot.features {
            items.push(PlanItem {
                count: feature.count,
                ..item(
                    ItemKind::Feature(feature.kind),
                    &feature.detail,
                    Action::Later,
                    Note::WaitingForFeature,
                )
            });
        }
        for leftover in snapshot.leftovers.iter().filter(|l| l.count > 0) {
            items.push(PlanItem {
                count: Some(leftover.count),
                ..item(
                    ItemKind::Leftover(leftover.kind),
                    "",
                    Action::Skip,
                    Note::NotInLar,
                )
            });
        }
        Self { source, items }
    }
}

fn item(kind: ItemKind, name: &str, action: Action, note: Note) -> PlanItem {
    PlanItem {
        kind,
        name: name.to_owned(),
        count: None,
        action,
        note: Some(note),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migration::{Leftover, SourceAccount, SourceApp, SourceFeature, SourceMount};

    fn account(name: &str, hash: Option<&str>, two_factor: bool) -> SourceAccount {
        SourceAccount {
            username: name.into(),
            password_hash: hash.map(Into::into),
            two_factor,
        }
    }

    fn find(plan: &MigrationPlan, kind: ItemKind) -> Vec<&PlanItem> {
        plan.items.iter().filter(|i| i.kind == kind).collect()
    }

    #[test]
    fn first_account_is_imported_into_an_empty_lar() {
        let snapshot = Snapshot {
            accounts: vec![
                account("lucas", Some("$scrypt$x"), false),
                account("guest", Some("h"), false),
            ],
            ..Snapshot::default()
        };
        let plan = MigrationPlan::build(SourceKind::Homeio, &snapshot, Target::default());
        let accounts = find(&plan, ItemKind::Account);
        assert_eq!(accounts[0].action, Action::Import);
        assert_eq!(accounts[1].note, Some(Note::ExtraAccount));
        assert_eq!(plan.items[0].kind, ItemKind::Files);
    }

    #[test]
    fn account_is_skipped_when_lar_already_has_one() {
        let snapshot = Snapshot {
            accounts: vec![account("lucas", Some("h"), true)],
            ..Snapshot::default()
        };
        let plan = MigrationPlan::build(SourceKind::Homeio, &snapshot, Target { has_account: true });
        let accounts = find(&plan, ItemKind::Account);
        assert_eq!(accounts[0].note, Some(Note::AccountExists));
        assert_eq!(accounts[1].note, Some(Note::TwoFactorNotMigrated));
    }

    #[test]
    fn unusable_accounts_need_the_user() {
        for (name, hash, note) in [
            ("lu cas", Some("h"), Note::InvalidUsername),
            ("lucas", None, Note::UnknownPasswordFormat),
        ] {
            let snapshot = Snapshot {
                accounts: vec![account(name, hash, false)],
                ..Snapshot::default()
            };
            let plan = MigrationPlan::build(SourceKind::Homeio, &snapshot, Target::default());
            let accounts = find(&plan, ItemKind::Account);
            assert_eq!(
                (accounts[0].action, accounts[0].note),
                (Action::Manual, Some(note))
            );
        }
    }

    #[test]
    fn apps_without_compose_are_manual() {
        let app = |id: &str, compose: Option<&str>| SourceApp {
            id: id.into(),
            name: id.into(),
            icon: None,
            web_port: None,
            project: id.into(),
            compose: compose.map(Into::into),
        };
        let snapshot = Snapshot {
            apps: vec![app("jellyfin", Some("services: {}")), app("lost", None)],
            network_mounts: vec![SourceMount {
                host: "nas".into(),
                share: "media".into(),
                mount_path: "/DATA/.Network/nas".into(),
            }],
            features: vec![SourceFeature {
                kind: FeatureKind::WakeDevices,
                detail: String::new(),
                count: Some(2),
            }],
            leftovers: vec![
                Leftover {
                    kind: LeftoverKind::Photos,
                    count: 3,
                },
                Leftover {
                    kind: LeftoverKind::AiKeys,
                    count: 0,
                },
            ],
            ..Snapshot::default()
        };
        let plan = MigrationPlan::build(SourceKind::Homeio, &snapshot, Target::default());
        let apps = find(&plan, ItemKind::App);
        assert_eq!(apps[0].action, Action::Later);
        assert_eq!(apps[1].note, Some(Note::ComposeMissing));
        assert_eq!(find(&plan, ItemKind::NetworkMount)[0].name, "//nas/media");
        let wake = find(&plan, ItemKind::Feature(FeatureKind::WakeDevices));
        assert_eq!((wake[0].action, wake[0].count), (Action::Later, Some(2)));
        let photos = find(&plan, ItemKind::Leftover(LeftoverKind::Photos));
        assert_eq!(photos[0].count, Some(3));
        assert!(find(&plan, ItemKind::Leftover(LeftoverKind::AiKeys)).is_empty());
    }
}
