//! What was actually checked for the selected recipe.

use lar_domain::store::StoreVerification;
use serde::Serialize;
use ts_rs::TS;

/// A dated registry snapshot. The index digest identifies the tested image.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreVerificationDto {
    pub image: String,
    pub index: String,
    pub checked: String,
    pub platforms: Vec<PlatformCheckDto>,
}

/// Test dates remain absent until that platform was actually exercised.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlatformCheckDto {
    pub arch: String,
    pub manifest: String,
    pub installed: Option<String>,
    pub restored: Option<String>,
}

impl From<&StoreVerification> for StoreVerificationDto {
    fn from(proof: &StoreVerification) -> Self {
        Self {
            image: proof.image.clone(),
            index: proof.index.clone(),
            checked: proof.checked.clone(),
            platforms: proof
                .platforms
                .iter()
                .map(|(arch, p)| PlatformCheckDto {
                    arch: arch.clone(),
                    manifest: p.manifest.clone(),
                    installed: p.installed.clone(),
                    restored: p.restored.clone(),
                })
                .collect(),
        }
    }
}
