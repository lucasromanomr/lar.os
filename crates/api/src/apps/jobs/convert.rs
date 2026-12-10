use axum::Json;
use axum::extract::State;
use lar_application::apps::CustomDraft;
use lar_domain::apps::{ComposeUrl, CustomSource};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppJobsState;
use super::form::AppFormDto;
use super::plan::InstallPreviewDto;
use crate::error::ApiError;

/// Body of `POST /api/v1/apps/custom/convert`: what the user has for the app.
#[derive(Debug, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ConvertRequest {
    /// A pasted Compose file.
    Compose { compose: String },
    /// An `https` link to a Compose file.
    Url { url: String },
    /// A `docker run ...` command.
    DockerRun { command: String },
    /// A one-container form.
    Form { form: AppFormDto },
}

/// The Compose file to install, with what installing it would do.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConvertedAppDto {
    /// Compose YAML; send it to `POST /custom` as is or after editing.
    pub compose: String,
    /// Dropped options and values to check, in English.
    pub warnings: Vec<String>,
    /// Suggested id and name, permissions and ports.
    pub preview: InstallPreviewDto,
}

impl From<CustomDraft> for ConvertedAppDto {
    fn from(d: CustomDraft) -> Self {
        Self {
            compose: d.compose,
            warnings: d.warnings,
            preview: d.preview.into(),
        }
    }
}

/// `POST /api/v1/apps/custom/convert`: turns a link, a `docker run` command or a
/// form into a Compose file and previews it. Nothing is installed.
pub async fn handle(
    State(state): State<AppJobsState>,
    Json(req): Json<ConvertRequest>,
) -> Result<Json<ConvertedAppDto>, ApiError> {
    let source = match req {
        ConvertRequest::Compose { compose } => CustomSource::Compose(compose),
        ConvertRequest::Url { url } => CustomSource::Url(ComposeUrl::parse(&url)?),
        ConvertRequest::DockerRun { command } => CustomSource::DockerRun(command),
        ConvertRequest::Form { form } => CustomSource::Form(form.into()),
    };
    Ok(Json(state.convert.execute(source).await?.into()))
}
