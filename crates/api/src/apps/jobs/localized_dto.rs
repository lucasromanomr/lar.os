//! Catalog texts given in English and, sometimes, Portuguese, as the UI gets them.

use lar_domain::store::LocalizedText;
use serde::Serialize;
use ts_rs::TS;

/// A catalog text (install notes, a variable's description) in English and,
/// when the catalog has it, Portuguese; the UI picks its language. Plain
/// text: `` `x` `` marks a value to copy; nothing in it is HTML.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LocalizedTextDto {
    pub en: String,
    pub pt_br: Option<String>,
}

impl LocalizedTextDto {
    /// `None` when the text is blank.
    pub fn of(text: LocalizedText) -> Option<Self> {
        (!text.en.trim().is_empty()).then_some(Self {
            en: text.en,
            pt_br: text.pt_br,
        })
    }
}
