use std::collections::HashMap;
use std::sync::LazyLock;

use lar_domain::notifications::{Message, MessageRenderer, NewNotification};
use lar_domain::settings::Language;

/// The UI's catalogs, built into the binary so emails and chat messages use the
/// same words as the notification center. Only `notifications.event.*` keys are kept.
static CATALOGS: LazyLock<[HashMap<String, String>; 2]> = LazyLock::new(|| {
    [
        events(include_str!("../../../../web/src/i18n/en.json")),
        events(include_str!("../../../../web/src/i18n/pt-BR.json")),
    ]
});

const PREFIX: &str = "notifications.event.";

fn events(json: &str) -> HashMap<String, String> {
    let all: HashMap<String, String> = serde_json::from_str(json).unwrap_or_default();
    all.into_iter().filter(|(k, _)| k.starts_with(PREFIX)).collect()
}

/// Words notifications from `notifications.event.<camelCode>.title` and `.body`,
/// filling `{param}` placeholders; English when the language lacks a key, and
/// the notification's own English message when no catalog knows the code.
#[derive(Debug, Clone, Default)]
pub struct CatalogRenderer;

impl CatalogRenderer {
    pub fn new() -> Self {
        Self
    }
}

impl MessageRenderer for CatalogRenderer {
    fn render(&self, n: &NewNotification, language: Language) -> Message {
        let [en, pt] = &*CATALOGS;
        let primary = match language {
            Language::PtBr => pt,
            Language::En => en,
        };
        let base = format!("{PREFIX}{}", camel(&n.code));
        let lookup = |suffix: &str| {
            let key = format!("{base}.{suffix}");
            primary
                .get(&key)
                .or_else(|| en.get(&key))
                .map(|t| fill(t, &n.params))
        };
        match lookup("title") {
            Some(title) => Message {
                title,
                body: lookup("body").unwrap_or_default(),
            },
            None => Message {
                title: format!("LarOS: {}", n.message),
                body: n.message.clone(),
            },
        }
    }
}

/// `disk_health_worse` → `diskHealthWorse`, the catalog's key style.
fn camel(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut upper = false;
    for c in code.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

fn fill(template: &str, params: &[(String, String)]) -> String {
    params.iter().fold(template.to_owned(), |text, (k, v)| {
        text.replace(&format!("{{{k}}}"), v)
    })
}

#[cfg(test)]
mod tests {
    use lar_domain::notifications::{Category, Level};

    use super::*;

    #[test]
    fn words_known_codes_in_the_language_with_params() {
        let n = NewNotification::new(Category::System, Level::Info, "notification_test", "test")
            .with("channel", "Celular");
        let pt = CatalogRenderer.render(&n, Language::PtBr);
        let en = CatalogRenderer.render(&n, Language::En);
        assert!(pt.title.contains("LarOS"), "{pt:?}");
        assert_ne!(pt.title, en.title);
        assert!(pt.body.contains("Celular"), "{pt:?}");
    }

    #[test]
    fn unknown_codes_use_the_english_message() {
        let n = NewNotification::new(
            Category::System,
            Level::Info,
            "something_new",
            "Something new happened",
        );
        let m = CatalogRenderer.render(&n, Language::PtBr);
        assert_eq!(m.body, "Something new happened");
    }

    #[test]
    fn camel_case_matches_the_ui() {
        assert_eq!(camel("disk_health_worse"), "diskHealthWorse");
        assert_eq!(fill("{a} and {b}", &[("a".into(), "1".into())]), "1 and {b}");
    }
}
