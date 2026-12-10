use std::time::SystemTime;

use super::{ByteStream, RelativePath};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    /// The link itself, never followed when listing.
    Symlink,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Dir => "dir",
            Self::Symlink => "symlink",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "file" => Some(Self::File),
            "dir" => Some(Self::Dir),
            "symlink" => Some(Self::Symlink),
            _ => None,
        }
    }
}

/// One item in a folder of the files root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: RelativePath,
    pub kind: EntryKind,
    pub size_bytes: u64,
    pub modified: SystemTime,
}

/// What a download sends back, depending on the byte range asked for.
#[derive(Debug)]
pub enum Download {
    Full {
        entry: Entry,
        body: ByteStream,
    },
    /// Inclusive `first..=last` bytes of a file of `entry.size_bytes`.
    Partial {
        entry: Entry,
        first: u64,
        last: u64,
        body: ByteStream,
    },
    RangeNotSatisfiable {
        size: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::EntryKind;

    #[test]
    fn kind_round_trips_through_text() {
        for kind in [EntryKind::File, EntryKind::Dir, EntryKind::Symlink] {
            assert_eq!(EntryKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(EntryKind::parse("pipe"), None);
    }
}
