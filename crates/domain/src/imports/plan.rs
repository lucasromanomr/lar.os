//! The planner: scanned source files in, copy operations out. Pure, so every
//! naming rule (date folders, kept sub-folders, name clashes) is unit tested.

use std::collections::HashSet;
use std::time::SystemTime;

use super::{ImportFilter, ImportRequest, Organize, YearMonth, is_media};
use crate::files::RelativePath;

/// Folder for files whose date is unknown when organising by date.
const UNDATED: &str = "Undated";

/// A regular file found under the import source (symlinks are never listed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    /// Relative to the files root.
    pub path: RelativePath,
    pub size: u64,
    pub modified: SystemTime,
    /// Month the photo was taken (EXIF), when it could be read cheaply.
    pub taken: Option<YearMonth>,
}

/// One file to bring in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOp {
    pub source: RelativePath,
    /// Relative to the files root; unique within one plan.
    pub target: RelativePath,
    pub size: u64,
    /// Kept on the copy.
    pub modified: SystemTime,
}

/// Turns the scanned files into copy operations, in path order:
/// - the filter drops non-media files when asked;
/// - `Organize::None` keeps the sub-folders below the source,
///   `Organize::ByDate` puts each file in `YYYY/MM` (EXIF month, else the
///   modification month, else `Undated`);
/// - two files landing on the same name get `name (2).ext`, `name (3).ext`...
///
/// Clashes with files already in the destination are the worker's job: it
/// needs the disk to compare contents.
pub fn plan(request: &ImportRequest, mut files: Vec<SourceFile>) -> Vec<CopyOp> {
    files.sort_by(|a, b| a.path.as_str().cmp(b.path.as_str()));
    let mut used = HashSet::new();
    files
        .into_iter()
        .filter_map(|f| {
            let name = f.path.name()?.to_owned();
            if request.filter == ImportFilter::Media && !is_media(&name) {
                return None;
            }
            let dir = target_dir(request, &f)?;
            let target = (1..)
                .map(|n| join(&dir, &numbered(&name, n)))
                .find(|t| t.as_ref().is_none_or(|t| !used.contains(t.as_str())))??;
            used.insert(target.as_str().to_owned());
            Some(CopyOp {
                source: f.path,
                target,
                size: f.size,
                modified: f.modified,
            })
        })
        .collect()
}

/// `IMG.JPG` with `n = 3` is `IMG (3).JPG`; `n = 1` is the name itself.
pub fn numbered(name: &str, n: u32) -> String {
    if n <= 1 {
        return name.to_owned();
    }
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem} ({n}).{ext}"),
        _ => format!("{name} ({n})"),
    }
}

fn target_dir(request: &ImportRequest, f: &SourceFile) -> Option<String> {
    let sub = match request.organize {
        Organize::ByDate => f
            .taken
            .or_else(|| YearMonth::of(f.modified))
            .map_or_else(|| UNDATED.to_owned(), YearMonth::folder),
        Organize::None => {
            let rest = f.path.as_str().strip_prefix(request.source.as_str())?;
            let rest = rest.strip_prefix('/')?;
            rest.rsplit_once('/')
                .map(|(dir, _)| dir.to_owned())
                .unwrap_or_default()
        }
    };
    Some(match (request.destination.as_str(), sub.as_str()) {
        (dest, "") => dest.to_owned(),
        ("", sub) => sub.to_owned(),
        (dest, sub) => format!("{dest}/{sub}"),
    })
}

fn join(dir: &str, name: &str) -> Option<RelativePath> {
    let joined = if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    };
    RelativePath::parse(&joined).ok()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::imports::ImportMode;

    const JULY_2024: u64 = 1_720_000_000;

    fn file(path: &str, taken: Option<(u16, u8)>) -> SourceFile {
        SourceFile {
            path: RelativePath::parse(path).unwrap(),
            size: 10,
            modified: UNIX_EPOCH + Duration::from_secs(JULY_2024),
            taken: taken.and_then(|(y, m)| YearMonth::new(y, m)),
        }
    }

    fn request(filter: ImportFilter, organize: Organize, destination: &str) -> ImportRequest {
        ImportRequest::new(
            RelativePath::parse("Volumes/Card").unwrap(),
            RelativePath::parse(destination).unwrap(),
            ImportMode::Copy,
            filter,
            organize,
            true,
        )
        .unwrap()
    }

    fn targets(ops: &[CopyOp]) -> Vec<&str> {
        ops.iter().map(|o| o.target.as_str()).collect()
    }

    #[test]
    fn by_date_uses_exif_then_mtime_and_numbers_clashes() {
        let files = vec![
            file("Volumes/Card/DCIM/101/IMG_1.JPG", Some((2023, 12))),
            file("Volumes/Card/DCIM/100/IMG_1.JPG", Some((2023, 12))),
            file("Volumes/Card/DCIM/100/clip.mov", None),
            file("Volumes/Card/notes.txt", None),
        ];
        let ops = plan(&request(ImportFilter::Media, Organize::ByDate, "Photos"), files);
        assert_eq!(
            targets(&ops),
            [
                "Photos/2023/12/IMG_1.JPG",
                "Photos/2024/07/clip.mov",
                "Photos/2023/12/IMG_1 (2).JPG"
            ]
        );
        assert_eq!(ops[0].source.as_str(), "Volumes/Card/DCIM/100/IMG_1.JPG");
    }

    #[test]
    fn keeps_sub_folders_and_takes_everything_when_asked() {
        let files = vec![
            file("Volumes/Card/a/b/x.txt", None),
            file("Volumes/Card/top.jpg", None),
        ];
        let ops = plan(
            &request(ImportFilter::All, Organize::None, "Backup"),
            files.clone(),
        );
        assert_eq!(targets(&ops), ["Backup/a/b/x.txt", "Backup/top.jpg"]);
        let ops = plan(&request(ImportFilter::All, Organize::None, ""), files);
        assert_eq!(targets(&ops), ["a/b/x.txt", "top.jpg"]);
    }

    #[test]
    fn undated_files_have_their_own_folder() {
        let mut f = file("Volumes/Card/old.jpg", None);
        f.modified = UNIX_EPOCH - Duration::from_secs(10);
        let ops = plan(&request(ImportFilter::Media, Organize::ByDate, "P"), vec![f]);
        assert_eq!(targets(&ops), ["P/Undated/old.jpg"]);
    }

    #[test]
    fn numbered_names() {
        assert_eq!(numbered("IMG.JPG", 1), "IMG.JPG");
        assert_eq!(numbered("IMG.JPG", 2), "IMG (2).JPG");
        assert_eq!(numbered("a.tar.gz", 3), "a.tar (3).gz");
        assert_eq!(numbered("README", 2), "README (2)");
        assert_eq!(numbered(".hidden", 2), ".hidden (2)");
    }
}
