//! The variables the install dialog shows, with what still needs a value.

use lar_domain::apps::{EnvNeed, EnvVar};
use serde::Serialize;
use ts_rs::TS;

use super::localized_dto::LocalizedTextDto;

/// Whether a variable is usable as the store file writes it.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EnvNeedDto {
    /// It has a value.
    Set,
    /// Blank or naming a variable nothing defines: the user should fill it in.
    Missing,
    /// Blank: LarOS fills it with a random secret unless the user types one.
    Generated,
}

/// One variable of the store file; edits go back as `env` entries of the
/// install request, one per service.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlannedEnvDto {
    /// Every service that declares it with this value.
    pub services: Vec<String>,
    pub name: String,
    /// The catalog's value; empty unless `need` is `set`.
    pub value: String,
    pub need: EnvNeedDto,
    /// The catalog's description of the variable.
    pub description: Option<LocalizedTextDto>,
}

impl From<EnvVar> for PlannedEnvDto {
    fn from(v: EnvVar) -> Self {
        Self {
            services: v.services,
            name: v.name,
            value: v.value,
            need: match v.need {
                EnvNeed::Set => EnvNeedDto::Set,
                EnvNeed::Missing => EnvNeedDto::Missing,
                EnvNeed::Generated => EnvNeedDto::Generated,
            },
            description: LocalizedTextDto::of(v.description),
        }
    }
}
