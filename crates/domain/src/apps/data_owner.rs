//! Who an app's data folders belong to.
//!
//! Docker creates a missing bind-mount folder owned by root, so an image that
//! runs as an ordinary user (OpenList runs as `1001`) cannot write to it and
//! restarts forever. LarOS creates those folders itself, owned by the user the
//! container runs as. The rules here decide that user; the files port applies it.

/// A numeric user and group that a folder is given to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderOwner {
    pub uid: u32,
    pub gid: u32,
}

/// A container's `user`, as Compose (`user:`) or the image (`Config.User`) states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerUser {
    /// Nothing stated: the next source decides, and in the end it is root.
    Unset,
    /// `0`, `root` or `0:<group>`: the container can write anywhere.
    Root,
    /// A numeric user; a missing or named group takes the user's number.
    Id(FolderOwner),
    /// A user name: its number lives in the image's `/etc/passwd`, which
    /// LarOS does not read, so the configured app user stands in for it.
    Named,
}

impl ContainerUser {
    /// Reads `uid[:gid]` or `name[:group]`. An empty or missing text is `Unset`.
    pub fn parse(text: Option<&str>) -> Self {
        let text = text.map(str::trim).unwrap_or_default();
        if text.is_empty() {
            return Self::Unset;
        }
        let (user, group) = match text.split_once(':') {
            Some((user, group)) => (user.trim(), group.trim()),
            None => (text, ""),
        };
        match user.parse::<u32>() {
            Ok(0) => Self::Root,
            Ok(uid) => Self::Id(FolderOwner {
                uid,
                gid: group.parse().unwrap_or(uid),
            }),
            Err(_) if user == "root" => Self::Root,
            Err(_) if user.is_empty() => Self::Unset,
            Err(_) => Self::Named,
        }
    }
}

/// The owner a service's data folders get, or `None` to leave them to root.
///
/// The Compose `user:` wins over the image's `Config.User`. A named user gets
/// `fallback` (the configured `PUID`/`PGID`). Root, or no user at all, keeps
/// the folders root's: such images start as root and, when they drop to
/// another user (`PUID` images), set up their own folders.
pub fn folder_owner(
    compose: ContainerUser,
    image: ContainerUser,
    fallback: FolderOwner,
) -> Option<FolderOwner> {
    let user = match compose {
        ContainerUser::Unset => image,
        stated => stated,
    };
    match user {
        ContainerUser::Unset | ContainerUser::Root => None,
        ContainerUser::Id(owner) => Some(owner),
        ContainerUser::Named => Some(fallback),
    }
    .filter(|owner| owner.uid != 0)
}

/// A bind-mounted folder inside an app's data folder and the owner it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFolder {
    /// Path below the app's data folder, `/`-separated, with no `.` or `..`
    /// segments; empty for the data folder itself.
    pub folder: String,
    pub owner: FolderOwner,
}

/// What a pass over an app's data folders changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OwnershipReport {
    /// Folders that were missing and were created.
    pub created: u32,
    /// Existing files and folders handed from root to the app's user.
    pub fixed: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUID: FolderOwner = FolderOwner { uid: 1000, gid: 1000 };

    fn id(uid: u32, gid: u32) -> ContainerUser {
        ContainerUser::Id(FolderOwner { uid, gid })
    }

    #[test]
    fn parses_compose_and_image_users() {
        assert_eq!(ContainerUser::parse(Some("1001")), id(1001, 1001));
        assert_eq!(ContainerUser::parse(Some("1001:1001")), id(1001, 1001));
        assert_eq!(ContainerUser::parse(Some(" 1001:100 ")), id(1001, 100));
        assert_eq!(ContainerUser::parse(Some("1001:users")), id(1001, 1001));
        assert_eq!(ContainerUser::parse(Some("abc")), ContainerUser::Named);
        assert_eq!(ContainerUser::parse(Some("abc:100")), ContainerUser::Named);
        assert_eq!(ContainerUser::parse(Some("")), ContainerUser::Unset);
        assert_eq!(ContainerUser::parse(None), ContainerUser::Unset);
        assert_eq!(ContainerUser::parse(Some("0")), ContainerUser::Root);
        assert_eq!(ContainerUser::parse(Some("0:1000")), ContainerUser::Root);
        assert_eq!(ContainerUser::parse(Some("root")), ContainerUser::Root);
    }

    #[test]
    fn compose_wins_then_image_then_root() {
        let owner = |uid, gid| Some(FolderOwner { uid, gid });
        assert_eq!(folder_owner(id(1001, 1001), id(5, 5), PUID), owner(1001, 1001));
        assert_eq!(folder_owner(ContainerUser::Unset, id(5, 6), PUID), owner(5, 6));
        assert_eq!(
            folder_owner(ContainerUser::Named, id(5, 6), PUID),
            owner(1000, 1000)
        );
        assert_eq!(
            folder_owner(ContainerUser::Unset, ContainerUser::Named, PUID),
            owner(1000, 1000)
        );
        assert_eq!(folder_owner(ContainerUser::Root, id(5, 6), PUID), None);
        assert_eq!(
            folder_owner(ContainerUser::Unset, ContainerUser::Unset, PUID),
            None
        );
        assert_eq!(
            folder_owner(ContainerUser::Unset, ContainerUser::Root, PUID),
            None
        );
        let root_fallback = FolderOwner { uid: 0, gid: 0 };
        assert_eq!(
            folder_owner(ContainerUser::Named, ContainerUser::Unset, root_fallback),
            None
        );
    }
}
