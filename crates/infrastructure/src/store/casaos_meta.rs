//! Reading `x-casaos` metadata values: scalars, lists, per-locale texts and
//! the notes the catalog shows before an install.

use lar_domain::store::LocalizedText;
use serde_json::{Map, Value};

/// A scalar as text; blank counts as missing.
pub(super) fn text(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

pub(super) fn field(meta: &Map<String, Value>, key: &str) -> Option<String> {
    meta.get(key).and_then(text)
}

/// A list of scalars, skipping blanks and anything else.
pub(super) fn list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|items| items.iter().filter_map(text).collect())
        .unwrap_or_default()
}

/// A text given per locale (`en_US: ...`) or as one plain string. English is
/// `en_US`, then `en_GB`, then any locale; Portuguese is `pt_BR`, then `pt_PT`.
pub(super) fn localized(v: Option<&Value>) -> LocalizedText {
    match v {
        Some(Value::Object(by_locale)) => {
            let get = |k: &str| by_locale.get(k).and_then(text);
            let en = get("en_US")
                .or_else(|| get("en_GB"))
                .or_else(|| by_locale.values().find_map(text))
                .unwrap_or_default();
            LocalizedText::new(en, get("pt_BR").or_else(|| get("pt_PT")))
        }
        Some(other) => LocalizedText::new(text(other).unwrap_or_default(), None),
        None => LocalizedText::default(),
    }
}

/// Locale keys of a per-locale text, such as `en_US`, as opposed to other keys.
fn is_locale(key: &str) -> bool {
    let b = key.as_bytes();
    b.len() == 5
        && b[2] == b'_'
        && b[..2].iter().all(u8::is_ascii_lowercase)
        && b[3..].iter().all(u8::is_ascii_uppercase)
}

/// `tips.before_install`: default sign-in details and first-run notes. A few
/// files put the per-locale text straight under `tips`; that counts too.
pub(super) fn notes(meta: &Map<String, Value>) -> LocalizedText {
    let Some(tips) = meta.get("tips").and_then(Value::as_object) else {
        return LocalizedText::default();
    };
    if let Some(before) = tips.get("before_install") {
        return localized(Some(before));
    }
    let by_locale: Map<String, Value> = tips
        .iter()
        .filter(|(k, _)| is_locale(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    localized(Some(&Value::Object(by_locale)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(yaml: &str) -> Map<String, Value> {
        serde_saphyr::from_str(yaml).unwrap()
    }

    #[test]
    fn reads_before_install_notes_in_both_languages() {
        let m = meta(
            "tips:\n  before_install:\n    zh_CN: x\n    en_US: |\n      Default username: `admin`\n    pt_PT: Utilizador `admin`\n  custom: null\n",
        );
        let n = notes(&m);
        assert_eq!(n.en, "Default username: `admin`");
        assert_eq!(n.pt_br.as_deref(), Some("Utilizador `admin`"));
    }

    #[test]
    fn reads_notes_written_straight_under_tips() {
        let n = notes(&meta("tips:\n  en_US: Token in the log\n  custom: 3\n"));
        assert_eq!(n.en, "Token in the log");
        assert_eq!(notes(&meta("tips: {}")), LocalizedText::default());
        assert_eq!(notes(&meta("title: x")), LocalizedText::default());
        assert_eq!(notes(&meta("tips:\n  before_install: Plain\n")).en, "Plain");
    }
}
