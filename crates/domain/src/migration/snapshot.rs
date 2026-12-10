use crate::apps::AppId;

/// The systems LarOS can migrate from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Homeio,
}

/// What the old system holds, already translated into LarOS's terms.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub accounts: Vec<SourceAccount>,
    pub apps: Vec<SourceApp>,
    /// Containers the old system shows but did not deploy; they keep running as they are.
    pub loose_containers: Vec<String>,
    pub links: Vec<SourceLink>,
    pub shares: Vec<SourceShare>,
    pub network_mounts: Vec<SourceMount>,
    pub timezone: Option<String>,
    /// Settings of features LarOS will have later (tunnel, mail, backup...), without their secrets.
    pub features: Vec<SourceFeature>,
    /// Kinds of data LarOS has no place for, with how many there are.
    pub leftovers: Vec<Leftover>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SourceAccount {
    pub username: String,
    /// In a format LarOS's password check accepts (PHC string), or `None` if it could not be read.
    pub password_hash: Option<String>,
    pub two_factor: bool,
}

impl std::fmt::Debug for SourceAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SourceAccount")
            .field("username", &self.username)
            .field("two_factor", &self.two_factor)
            .finish_non_exhaustive()
    }
}

/// An installed app, with its compose file already adapted to run under LarOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceApp {
    /// LarOS's id for it.
    pub id: AppId,
    pub name: String,
    pub icon: Option<String>,
    pub web_port: Option<u16>,
    /// The Docker Compose project it runs under today.
    pub project: String,
    /// `None` when the old system lost its compose file.
    pub compose: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLink {
    pub name: String,
    pub url: String,
}

/// A folder shared on the local network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceShare {
    pub name: String,
    pub path: String,
}

/// A folder from another machine mounted here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMount {
    pub host: String,
    pub share: String,
    pub mount_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftoverKind {
    PublicLinks,
    Photos,
    AiKeys,
    ScheduledTasks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leftover {
    pub kind: LeftoverKind,
    pub count: usize,
}

/// A configured feature of the old system that LarOS brings over once it has its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureKind {
    RemoteAccess,
    Notifications,
    BackupSettings,
    Domains,
    WakeDevices,
    ExtraStores,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFeature {
    pub kind: FeatureKind,
    /// Something to recognise it by, never a secret (a domain, a mail server). May be empty.
    pub detail: String,
    /// How many, for lists (devices, stores).
    pub count: Option<usize>,
}
