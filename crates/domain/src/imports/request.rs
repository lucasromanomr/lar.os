use crate::DomainError;
use crate::files::RelativePath;

/// Copy keeps the source; move deletes each source file once it is safely copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    Copy,
    Move,
}

/// Which files are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFilter {
    All,
    /// Photos and videos only ([`super::is_media`]).
    Media,
}

/// Where files land inside the destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Organize {
    /// Same sub-folders as in the source.
    None,
    /// `YYYY/MM` from the photo's EXIF date, else the file's modification time.
    ByDate,
}

/// A validated import request. Both paths are relative to the files root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRequest {
    pub source: RelativePath,
    pub destination: RelativePath,
    pub mode: ImportMode,
    pub filter: ImportFilter,
    pub organize: Organize,
    /// Skip a file when the target already holds the same content.
    pub skip_duplicates: bool,
}

impl ImportRequest {
    /// Refuses the files root as source and a destination inside the source
    /// (by name; the adapter checks again after symlinks).
    pub fn new(
        source: RelativePath,
        destination: RelativePath,
        mode: ImportMode,
        filter: ImportFilter,
        organize: Organize,
        skip_duplicates: bool,
    ) -> Result<Self, DomainError> {
        if source.is_root() {
            return Err(DomainError::Invalid(
                "the whole files root cannot be imported".into(),
            ));
        }
        if is_within(&destination, &source) {
            return Err(DomainError::Invalid(
                "the destination cannot be inside the source".into(),
            ));
        }
        Ok(Self {
            source,
            destination,
            mode,
            filter,
            organize,
            skip_duplicates,
        })
    }
}

/// `path` is `dir` or below it.
fn is_within(path: &RelativePath, dir: &RelativePath) -> bool {
    path.ancestors_and_self().contains(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(source: &str, destination: &str) -> Result<ImportRequest, DomainError> {
        ImportRequest::new(
            RelativePath::parse(source).unwrap(),
            RelativePath::parse(destination).unwrap(),
            ImportMode::Copy,
            ImportFilter::Media,
            Organize::ByDate,
            true,
        )
    }

    #[test]
    fn destination_outside_the_source() {
        assert!(req("Volumes/Card", "Photos").is_ok());
        assert!(req("Volumes/Card", "").is_ok());
        assert!(req("Volumes/Card", "Volumes/Card2").is_ok());
        assert!(req("Volumes/Card", "Volumes/Card").is_err());
        assert!(req("Volumes/Card", "Volumes/Card/DCIM").is_err());
        assert!(req("", "Photos").is_err());
    }
}
