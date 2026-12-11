use std::fmt;

use crate::DomainError;

/// A path inside the files root, as the client names it: `/`-separated,
/// never absolute, never climbing out. The empty path is the root itself.
///
/// This only checks the shape; the adapter still resolves symlinks on disk.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct RelativePath(String);

impl RelativePath {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        if raw.contains('\0') {
            return Err(invalid("a path cannot contain NUL"));
        }
        if raw.starts_with('/') {
            return Err(invalid("a path must be relative to the files root"));
        }
        let trimmed = raw.strip_suffix('/').unwrap_or(raw);
        if trimmed.is_empty() {
            return Ok(Self::root());
        }
        for segment in trimmed.split('/') {
            match segment {
                "" => return Err(invalid("a path cannot have empty segments")),
                "." | ".." => return Err(invalid("a path cannot contain . or ..")),
                _ => {}
            }
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn root() -> Self {
        Self(String::new())
    }

    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The last segment; `None` for the root.
    pub fn name(&self) -> Option<&str> {
        if self.is_root() {
            return None;
        }
        Some(self.0.rsplit('/').next().unwrap_or(&self.0))
    }

    /// The containing folder; `None` for the root.
    pub fn parent(&self) -> Option<Self> {
        if self.is_root() {
            return None;
        }
        Some(match self.0.rfind('/') {
            Some(i) => Self(self.0[..i].to_owned()),
            None => Self::root(),
        })
    }

    pub fn child(&self, name: &FileName) -> Self {
        if self.is_root() {
            Self(name.0.clone())
        } else {
            Self(format!("{}/{}", self.0, name.0))
        }
    }

    /// Every path from the first segment down to this one: `a`, `a/b`, `a/b/c`.
    pub fn ancestors_and_self(&self) -> Vec<Self> {
        if self.is_root() {
            return Vec::new();
        }
        self.0
            .match_indices('/')
            .map(|(i, _)| Self(self.0[..i].to_owned()))
            .chain(std::iter::once(self.clone()))
            .collect()
    }

    /// `rest` below this folder: `a` joined with `b/c` is `a/b/c`.
    pub fn join(&self, rest: &Self) -> Self {
        match (self.is_root(), rest.is_root()) {
            (true, _) => rest.clone(),
            (_, true) => self.clone(),
            _ => Self(format!("{}/{}", self.0, rest.0)),
        }
    }

    /// The part of this path below `base`, or `None` when it is not inside `base`
    /// (`base` itself gives the root).
    pub fn below(&self, base: &Self) -> Option<Self> {
        if base.is_root() {
            return Some(self.clone());
        }
        if self.0 == base.0 {
            return Some(Self::root());
        }
        let rest = self.0.strip_prefix(&base.0)?.strip_prefix('/')?;
        Some(Self(rest.to_owned()))
    }
}

impl fmt::Display for RelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One path segment: a file or folder name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileName(String);

impl FileName {
    /// Linux `NAME_MAX`.
    pub(crate) const MAX_BYTES: usize = 255;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        if raw.is_empty() || raw == "." || raw == ".." {
            return Err(invalid("a name cannot be empty, . or .."));
        }
        if raw.contains('/') || raw.contains('\0') {
            return Err(invalid("a name cannot contain / or NUL"));
        }
        if raw.len() > Self::MAX_BYTES {
            return Err(invalid("a name can have at most 255 bytes"));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn invalid(msg: &str) -> DomainError {
    DomainError::Invalid(msg.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_and_takes_paths_apart() {
        let home = RelativePath::parse("Users/ana").unwrap();
        let doc = RelativePath::parse("docs/a.txt").unwrap();
        let full = home.join(&doc);
        assert_eq!(full.as_str(), "Users/ana/docs/a.txt");
        assert_eq!(full.below(&home), Some(doc));
        assert_eq!(home.below(&home), Some(RelativePath::root()));
        assert_eq!(RelativePath::root().join(&home), home);
        let other = RelativePath::parse("Users/anabel/x").unwrap();
        assert_eq!(other.below(&home), None);
    }

    fn ok(raw: &str) -> String {
        RelativePath::parse(raw)
            .map(|p| p.0)
            .unwrap_or_else(|e| panic!("{raw:?}: {e}"))
    }

    #[test]
    fn accepts_and_normalises_relative_paths() {
        assert_eq!(ok(""), "");
        assert!(RelativePath::parse("").unwrap().is_root());
        assert_eq!(ok("fotos/2024/"), "fotos/2024");
    }

    #[test]
    fn rejects_hostile_paths() {
        for raw in [
            "/etc/passwd",
            "/",
            "..",
            "../x",
            "a/../../x",
            "a/..",
            ".",
            "./a",
            "a/./b",
            "a//b",
            "//a",
            "a/b//",
            "a\0b",
            "\0",
        ] {
            assert!(RelativePath::parse(raw).is_err(), "{raw:?} should be rejected");
        }
    }

    #[test]
    fn keeps_odd_but_harmless_names() {
        assert_eq!(ok("a/b"), "a/b");
        assert_eq!(ok("a/b/"), "a/b");
        assert_eq!(ok("..."), "...");
        assert_eq!(ok("..a/b.."), "..a/b..");
        assert_eq!(ok("a\\..\\b"), "a\\..\\b");
        assert_eq!(ok(".hidden"), ".hidden");
    }

    #[test]
    fn navigates_parent_name_and_child() {
        let p = RelativePath::parse("a/b/c").unwrap();
        assert_eq!(p.name(), Some("c"));
        assert_eq!(p.parent().unwrap().as_str(), "a/b");
        assert_eq!(
            RelativePath::parse("a").unwrap().parent(),
            Some(RelativePath::root())
        );
        assert_eq!(RelativePath::root().parent(), None);
        assert_eq!(RelativePath::root().name(), None);
        let name = FileName::parse("d").unwrap();
        assert_eq!(p.child(&name).as_str(), "a/b/c/d");
        assert_eq!(RelativePath::root().child(&name).as_str(), "d");
        let chain: Vec<_> = p.ancestors_and_self().into_iter().map(|p| p.0).collect();
        assert_eq!(chain, ["a", "a/b", "a/b/c"]);
        assert!(RelativePath::root().ancestors_and_self().is_empty());
    }

    #[test]
    fn file_names_are_single_segments() {
        for raw in ["", ".", "..", "a/b", "/", "a\0", &"x".repeat(256)] {
            assert!(FileName::parse(raw).is_err(), "{raw:?} should be rejected");
        }
        assert!(FileName::parse(&"x".repeat(255)).is_ok());
        assert!(FileName::parse("résumé final.pdf").is_ok());
        assert!(FileName::parse("..x").is_ok());
    }
}
