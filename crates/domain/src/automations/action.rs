use crate::apps::{AppId, ContainerAction};

/// What an automation does when its trigger fires.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Sends a notification saying the automation ran (through every destination that wants it).
    Notify,
    /// Archive finished files to a mounted volume.
    Archive(super::ArchiveRule),
    /// Starts, stops or restarts an installed app.
    App { app: AppId, action: ContainerAction },
}

impl Action {
    /// The app this action touches, if any.
    pub fn app(&self) -> Option<&AppId> {
        match self {
            Self::App { app, .. } => Some(app),
            Self::Notify | Self::Archive(_) => None,
        }
    }
}
