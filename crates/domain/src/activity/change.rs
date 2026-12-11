use std::time::SystemTime;

/// Longest path kept; longer ones are cut (a file path in a URL can be very long).
const MAX_PATH: usize = 300;

/// A change to record: what was asked, by whom, and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewChange {
    /// The signed-in user's name.
    pub user: String,
    /// HTTP method: POST, PUT, PATCH or DELETE.
    pub method: String,
    /// Path without the query, cut at 300 characters.
    pub path: String,
    pub status: u16,
    /// Where the request came from, when known.
    pub address: Option<String>,
}

impl NewChange {
    /// Builds an entry; the query string is dropped (it may carry secrets) and the path is cut.
    pub fn new(user: &str, method: &str, path: &str, status: u16, address: Option<String>) -> Self {
        let path = path.split('?').next().unwrap_or_default();
        Self {
            user: user.to_owned(),
            method: method.to_ascii_uppercase(),
            path: path.chars().take(MAX_PATH).collect(),
            status,
            address,
        }
    }

    /// Whether a request with this method changes something (reads are not recorded).
    pub fn is_change(method: &str) -> bool {
        matches!(method, "POST" | "PUT" | "PATCH" | "DELETE")
    }
}

/// A recorded change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub id: i64,
    pub at: SystemTime,
    pub change: NewChange,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_the_query_and_cuts_long_paths() {
        let c = NewChange::new("lucas", "post", "/api/v1/x?token=secret", 200, None);
        assert_eq!((c.method.as_str(), c.path.as_str()), ("POST", "/api/v1/x"));
        let long = format!("/api/v1/files/{}", "a".repeat(400));
        assert_eq!(
            NewChange::new("u", "PUT", &long, 200, None).path.chars().count(),
            300
        );
    }

    #[test]
    fn only_writes_are_changes() {
        assert!(NewChange::is_change("DELETE"));
        assert!(!NewChange::is_change("GET"));
        assert!(!NewChange::is_change("OPTIONS"));
    }
}
