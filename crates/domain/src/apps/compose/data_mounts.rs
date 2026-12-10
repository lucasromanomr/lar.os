//! Bind mounts that land inside an app's own data folder, with the service
//! that mounts them, so LarOS can prepare those folders before Docker does.

use serde_json::Value;

use super::ComposeFile;
use super::settings::bind_source;
use crate::apps::ImageRef;

/// A bind mount whose host folder lies inside the app's data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataMount {
    /// Path below the data folder, `/`-separated, with no `.` or `..`
    /// segments; empty when the data folder itself is mounted.
    pub folder: String,
    /// The service's `user:`, as written.
    pub user: Option<String>,
    /// The service's image, when it names one.
    pub image: Option<ImageRef>,
}

impl ComposeFile {
    /// Bind mounts below `data_dir` (an absolute host path), in file order.
    /// A folder mounted by several services is listed once, for the first.
    /// Paths with `..` are left out: they could point anywhere.
    pub fn data_mounts(&self, data_dir: &str) -> Vec<DataMount> {
        let mut found: Vec<DataMount> = Vec::new();
        for (_, s) in self.services() {
            let user = s.get("user").and_then(user_text);
            let image = s.get("image").and_then(Value::as_str).map(ImageRef::parse);
            let volumes = s.get("volumes").and_then(Value::as_array).into_iter().flatten();
            for folder in volumes
                .filter_map(bind_source)
                .filter_map(|src| below(src, data_dir))
            {
                if !found.iter().any(|m| m.folder == folder) {
                    found.push(DataMount {
                        folder,
                        user: user.clone(),
                        image: image.clone(),
                    });
                }
            }
        }
        found
    }
}

/// `user: 1001` is a number in YAML; `user: "1001:1001"` a string.
fn user_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// `path` relative to `root`, by whole segments, or `None` when it is not
/// below `root` or has a `..` segment.
fn below(path: &str, root: &str) -> Option<String> {
    let segments = |p: &str| -> Option<Vec<String>> {
        let mut out = Vec::new();
        for seg in p.split('/').filter(|s| !s.is_empty() && *s != ".") {
            if seg == ".." {
                return None;
            }
            out.push(seg.to_owned());
        }
        Some(out)
    };
    let (path, root) = (segments(path)?, segments(root)?);
    path.strip_prefix(root.as_slice()).map(|rest| rest.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_folders_inside_the_data_folder_only() {
        let f = ComposeFile::parse(
            "services:
  a:
    image: openlist:4
    user: '1001:1001'
    volumes:
      - /srv/AppData/a/data:/opt/data
      - /srv/AppData/a/:/all
      - /srv/AppData/a/./conf//x/:/conf
      - /srv/AppData/a/../b:/escape
      - /srv/AppData/ab:/other
      - /srv/Media:/media
      - /var/run/docker.sock:/var/run/docker.sock
      - named:/named
      - {type: bind, source: /srv/AppData/a/long, target: /l}
  b:
    user: 1002
    volumes: ['/srv/AppData/a/data:/d', '/srv/AppData/a/b:/b']
",
        )
        .unwrap();
        let mounts = f.data_mounts("/srv/AppData/a");
        let folders: Vec<&str> = mounts.iter().map(|m| m.folder.as_str()).collect();
        assert_eq!(folders, ["data", "", "conf/x", "long", "b"]);
        assert_eq!(mounts[0].user.as_deref(), Some("1001:1001"));
        assert_eq!(mounts[0].image, Some(ImageRef::parse("openlist:4")));
        assert_eq!(mounts[4].user.as_deref(), Some("1002"));
        assert_eq!(mounts[4].image, None);
    }
}
