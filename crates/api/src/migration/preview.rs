use axum::Json;
use axum::extract::State;
use lar_domain::migration::{
    Action, FeatureKind, ItemKind, LeftoverKind, MigrationPlan, Note, PlanItem, SourceKind,
};
use serde::Serialize;
use ts_rs::TS;

use super::MigrationState;
use crate::error::ApiError;

/// Wire format of `GET /api/v1/migration/homeio`: one line per item of the old system.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MigrationPlanDto {
    pub source: SourceDto,
    pub items: Vec<PlanItemDto>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanItemDto {
    pub kind: ItemKindDto,
    pub name: String,
    #[ts(type = "number | null")]
    pub count: Option<usize>,
    pub action: ActionDto,
    /// Why the item got its action; the interface turns it into text.
    pub note: Option<NoteDto>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SourceDto {
    Homeio,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ItemKindDto {
    Files,
    Account,
    App,
    LooseContainer,
    Link,
    Share,
    NetworkMount,
    Timezone,
    RemoteAccess,
    Notifications,
    BackupSettings,
    Domains,
    WakeDevices,
    ExtraStores,
    PublicLinks,
    Photos,
    AiKeys,
    ScheduledTasks,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ActionDto {
    Import,
    Done,
    Keep,
    Later,
    Manual,
    Skip,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NoteDto {
    FilesStayInPlace,
    AccountExists,
    ExtraAccount,
    InvalidUsername,
    UnknownPasswordFormat,
    TwoFactorNotMigrated,
    ComposeMissing,
    AlreadyInLar,
    AdoptionFailed,
    /// Some images keep their tag: no registry digest (built here) or no container.
    ImageNotPinned,
    KeepsRunning,
    WaitingForLinks,
    OutsideFilesRoot,
    InvalidShareName,
    ImportFailed,
    PasswordNeeded,
    WaitingForSettings,
    WaitingForFeature,
    NotInLar,
}

impl From<MigrationPlan> for MigrationPlanDto {
    fn from(plan: MigrationPlan) -> Self {
        Self {
            source: match plan.source {
                SourceKind::Homeio => SourceDto::Homeio,
            },
            items: plan.items.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<PlanItem> for PlanItemDto {
    fn from(item: PlanItem) -> Self {
        Self {
            kind: item.kind.into(),
            name: item.name,
            count: item.count,
            action: item.action.into(),
            note: item.note.map(Into::into),
        }
    }
}

impl From<ItemKind> for ItemKindDto {
    fn from(kind: ItemKind) -> Self {
        match kind {
            ItemKind::Files => Self::Files,
            ItemKind::Account => Self::Account,
            ItemKind::App => Self::App,
            ItemKind::LooseContainer => Self::LooseContainer,
            ItemKind::Link => Self::Link,
            ItemKind::Share => Self::Share,
            ItemKind::NetworkMount => Self::NetworkMount,
            ItemKind::Timezone => Self::Timezone,
            ItemKind::Feature(FeatureKind::RemoteAccess) => Self::RemoteAccess,
            ItemKind::Feature(FeatureKind::Notifications) => Self::Notifications,
            ItemKind::Feature(FeatureKind::BackupSettings) => Self::BackupSettings,
            ItemKind::Feature(FeatureKind::Domains) => Self::Domains,
            ItemKind::Feature(FeatureKind::WakeDevices) => Self::WakeDevices,
            ItemKind::Feature(FeatureKind::ExtraStores) => Self::ExtraStores,
            ItemKind::Leftover(LeftoverKind::PublicLinks) => Self::PublicLinks,
            ItemKind::Leftover(LeftoverKind::Photos) => Self::Photos,
            ItemKind::Leftover(LeftoverKind::AiKeys) => Self::AiKeys,
            ItemKind::Leftover(LeftoverKind::ScheduledTasks) => Self::ScheduledTasks,
        }
    }
}

impl From<Action> for ActionDto {
    fn from(action: Action) -> Self {
        match action {
            Action::Import => Self::Import,
            Action::Done => Self::Done,
            Action::Keep => Self::Keep,
            Action::Later => Self::Later,
            Action::Manual => Self::Manual,
            Action::Skip => Self::Skip,
        }
    }
}

impl From<Note> for NoteDto {
    fn from(note: Note) -> Self {
        match note {
            Note::FilesStayInPlace => Self::FilesStayInPlace,
            Note::AccountExists => Self::AccountExists,
            Note::ExtraAccount => Self::ExtraAccount,
            Note::InvalidUsername => Self::InvalidUsername,
            Note::UnknownPasswordFormat => Self::UnknownPasswordFormat,
            Note::TwoFactorNotMigrated => Self::TwoFactorNotMigrated,
            Note::ComposeMissing => Self::ComposeMissing,
            Note::AlreadyInLar => Self::AlreadyInLar,
            Note::AdoptionFailed => Self::AdoptionFailed,
            Note::ImageNotPinned => Self::ImageNotPinned,
            Note::KeepsRunning => Self::KeepsRunning,
            Note::WaitingForLinks => Self::WaitingForLinks,
            Note::OutsideFilesRoot => Self::OutsideFilesRoot,
            Note::InvalidShareName => Self::InvalidShareName,
            Note::ImportFailed => Self::ImportFailed,
            Note::PasswordNeeded => Self::PasswordNeeded,
            Note::WaitingForSettings => Self::WaitingForSettings,
            Note::WaitingForFeature => Self::WaitingForFeature,
            Note::NotInLar => Self::NotInLar,
        }
    }
}

pub async fn handle(State(state): State<MigrationState>) -> Result<Json<MigrationPlanDto>, ApiError> {
    Ok(Json(state.preview_homeio.execute().await?.into()))
}
