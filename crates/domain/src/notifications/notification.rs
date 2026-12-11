use std::time::SystemTime;

use super::{Category, Level};

/// Longest code, param name or param value kept.
const MAX_FIELD: usize = 200;
/// Most params one notification carries.
const MAX_PARAMS: usize = 12;

/// An event another feature reports. `code` (snake_case, stable) names what
/// happened so the UI and outgoing messages word it in the reader's language,
/// filling in `params`; `message` is the English text for logs and for codes
/// no catalog knows yet.
#[derive(Debug, Clone, PartialEq)]
pub struct NewNotification {
    pub category: Category,
    pub level: Level,
    pub code: String,
    pub params: Vec<(String, String)>,
    pub message: String,
}

impl NewNotification {
    /// A notification without params. A code that is not snake_case is replaced
    /// by `event`, so a bad caller still gets its message through.
    pub fn new(category: Category, level: Level, code: &str, message: impl Into<String>) -> Self {
        let code = if is_code(code) { code } else { "event" };
        Self {
            category,
            level,
            code: code.to_owned(),
            params: Vec::new(),
            message: clip(message.into(), 1000),
        }
    }

    /// Adds a param the wording can show as `{name}`. Extra params past the
    /// limit and names that are not identifiers are dropped.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl ToString) -> Self {
        if self.params.len() < MAX_PARAMS && is_param_name(name) {
            self.params
                .push((name.to_owned(), clip(value.to_string(), MAX_FIELD)));
        }
        self
    }

    /// The value of param `name`, if set.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// A stored notification, as the center shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub id: i64,
    pub event: NewNotification,
    pub created_at: SystemTime,
    pub read: bool,
}

fn is_code(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_FIELD
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_param_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Cuts `s` to at most `max` bytes on a character boundary.
fn clip(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut end = max;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_good_codes_and_params() {
        let n = NewNotification::new(Category::Disks, Level::Warning, "disk_health_worse", "sda worse")
            .with("disk", "sda")
            .with("bad name", "x");
        assert_eq!(n.code, "disk_health_worse");
        assert_eq!(n.param("disk"), Some("sda"));
        assert_eq!(n.params.len(), 1);
    }

    #[test]
    fn replaces_bad_codes_and_clips_long_values() {
        let n =
            NewNotification::new(Category::System, Level::Info, "Bad Code", "x").with("v", "é".repeat(300));
        assert_eq!(n.code, "event");
        assert!(n.param("v").is_some_and(|v| v.len() <= MAX_FIELD));
    }

    #[test]
    fn caps_the_number_of_params() {
        let mut n = NewNotification::new(Category::System, Level::Info, "x", "x");
        for i in 0..20 {
            n = n.with(&format!("p{i}"), i);
        }
        assert_eq!(n.params.len(), MAX_PARAMS);
    }
}
