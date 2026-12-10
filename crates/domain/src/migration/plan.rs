use super::{FeatureKind, LeftoverKind, Snapshot, SourceKind};
use crate::apps::AppId;
use crate::auth::Username;
use crate::files::RelativePath;
use crate::shares::ShareName;

/// What LarOS already has, which changes what can be brought over.
#[derive(Debug, Clone, Default)]
pub struct Target {
    pub has_account: bool,
    /// Apps LarOS already runs; an old app with the same id is not taken over again.
    pub installed_apps: Vec<AppId>,
    /// Network shares LarOS already has; an old share with the same name is not added again.
    pub shares: Vec<ShareName>,
    /// LarOS's Files root as an absolute path. Shares are folders inside it.
    pub files_root: String,
}

impl Target {
    /// Where an old share's folder sits inside LarOS's Files root, if it does.
    pub fn share_path(&self, folder: &str) -> Option<RelativePath> {
        let root = self.files_root.trim_end_matches('/');
        let rest = folder.trim_end_matches('/').strip_prefix(root)?;
        if !(rest.is_empty() || rest.starts_with('/')) {
            return None;
        }
        RelativePath::parse(rest.trim_start_matches('/')).ok()
    }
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
    /// LarOS brings it over when the migration is applied.
    Import,
    /// Brought over by this run.
    Done,
    /// Stays where it is and keeps working.
    Keep,
    /// LarOS does not have this feature yet; brought over once it does.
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
    AlreadyInLar,
    /// Taking the app over failed; it was put back and runs under the old system.
    AdoptionFailed,
    /// Some of the app's images have no registry digest (built on this machine)
    /// or no running container, so LarOS keeps their tag instead of pinning the
    /// exact build; `reason` lists them.
    ImageNotPinned,
    KeepsRunning,
    WaitingForLinks,
    /// The shared folder is outside LarOS's Files root; point `LAR_FILES_ROOT` at it first.
    OutsideFilesRoot,
    InvalidShareName,
    /// Bringing the item over failed; see the reason.
    ImportFailed,
    PasswordNeeded,
    WaitingForSettings,
    /// LarOS does not have this feature yet; its secrets will have to be typed again.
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
    /// What went wrong, in words, when applying an item failed; with
    /// [`Note::ImageNotPinned`], the images left on their tag.
    pub reason: Option<String>,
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
                reason: None,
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
            let (action, note) = if target.installed_apps.contains(&app.id) {
                (Action::Skip, Some(Note::AlreadyInLar))
            } else if app.compose.is_none() {
                (Action::Manual, Some(Note::ComposeMissing))
            } else {
                (Action::Import, None)
            };
            items.push(PlanItem {
                kind: ItemKind::App,
                name: app.name.clone(),
                count: None,
                action,
                note,
                reason: None,
            });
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
            let (action, note) = match ShareName::parse(&share.name) {
                Err(_) => (Action::Manual, Some(Note::InvalidShareName)),
                Ok(name) if target.shares.iter().any(|s| s.same_as(&name)) => {
                    (Action::Skip, Some(Note::AlreadyInLar))
                }
                Ok(_) if target.share_path(&share.path).is_none() => {
                    (Action::Later, Some(Note::OutsideFilesRoot))
                }
                Ok(_) => (Action::Import, None),
            };
            items.push(PlanItem {
                kind: ItemKind::Share,
                name: share.name.clone(),
                count: None,
                action,
                note,
                reason: None,
            });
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
        reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migration::{Leftover, SourceAccount, SourceApp, SourceFeature, SourceMount, SourceShare};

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
        let target = Target {
            has_account: true,
            ..Target::default()
        };
        let plan = MigrationPlan::build(SourceKind::Homeio, &snapshot, target);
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
    fn shares_come_over_when_their_folder_is_in_the_files_root() {
        let share = |name: &str, path: &str| SourceShare {
            name: name.into(),
            path: path.into(),
        };
        let snapshot = Snapshot {
            shares: vec![
                share("torrents", "/DATA/torrents"),
                share("Media", "/DATA/Media"),
                share("usb", "/mnt/usb"),
                share("bad/name", "/DATA/x"),
            ],
            ..Snapshot::default()
        };
        let target = Target {
            shares: vec![ShareName::parse("media").unwrap()],
            files_root: "/DATA".into(),
            ..Target::default()
        };
        let plan = MigrationPlan::build(SourceKind::Homeio, &snapshot, target);
        let got: Vec<_> = plan
            .items
            .iter()
            .filter(|i| i.kind == ItemKind::Share)
            .map(|i| (i.name.as_str(), i.action, i.note))
            .collect();
        assert_eq!(
            got,
            [
                ("torrents", Action::Import, None),
                ("Media", Action::Skip, Some(Note::AlreadyInLar)),
                ("usb", Action::Later, Some(Note::OutsideFilesRoot)),
                ("bad/name", Action::Manual, Some(Note::InvalidShareName)),
            ]
        );
    }

    #[test]
    fn share_paths_stay_inside_the_files_root() {
        let target = Target {
            files_root: "/DATA/".into(),
            ..Target::default()
        };
        assert_eq!(target.share_path("/DATA/torrents/").unwrap().as_str(), "torrents");
        assert!(target.share_path("/DATA").unwrap().is_root());
        assert!(target.share_path("/DATABASE/x").is_none());
        assert!(target.share_path("/DATA/../etc").is_none());
    }

    #[test]
    fn apps_are_taken_over_unless_missing_or_present() {
        let app = |id: &str, compose: Option<&str>| SourceApp {
            id: AppId::parse(id).unwrap(),
            name: id.into(),
            icon: None,
            web_port: None,
            project: id.into(),
            compose: compose.map(Into::into),
        };
        let snapshot = Snapshot {
            apps: vec![
                app("jellyfin", Some("services: {}")),
                app("lost", None),
                app("immich", Some("services: {}")),
            ],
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
        let target = Target {
            has_account: false,
            installed_apps: vec![AppId::parse("immich").unwrap()],
            ..Target::default()
        };
        let plan = MigrationPlan::build(SourceKind::Homeio, &snapshot, target);
        let apps = find(&plan, ItemKind::App);
        assert_eq!((apps[0].action, apps[0].note), (Action::Import, None));
        assert_eq!(apps[1].note, Some(Note::ComposeMissing));
        assert_eq!(
            (apps[2].action, apps[2].note),
            (Action::Skip, Some(Note::AlreadyInLar))
        );
        assert_eq!(find(&plan, ItemKind::NetworkMount)[0].name, "//nas/media");
        let wake = find(&plan, ItemKind::Feature(FeatureKind::WakeDevices));
        assert_eq!((wake[0].action, wake[0].count), (Action::Later, Some(2)));
        let photos = find(&plan, ItemKind::Leftover(LeftoverKind::Photos));
        assert_eq!(photos[0].count, Some(3));
        assert!(find(&plan, ItemKind::Leftover(LeftoverKind::AiKeys)).is_empty());
    }
}
