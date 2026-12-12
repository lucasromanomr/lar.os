//! A scheduled copy may be partial. A required recovery point must never silently
//! drop a missing source, follow a redirected path or copy a shared live database.

use bollard::query_parameters::ListContainersOptionsBuilder;

use super::*;

impl LocalBackupSources {
    pub(super) async fn exclusive_paths(&self, id: &AppId, paths: &SourcePaths) -> Result<(), DomainError> {
        let intended = self.intended_app(id).await?;
        if paths.paths != intended.paths || paths.skipped != intended.skipped {
            return Err(DomainError::Forbidden);
        }
        for path in &paths.paths {
            if absolute(path).await? != *path {
                return Err(DomainError::Forbidden);
            }
        }
        let project = id.project().to_string();
        let options = ListContainersOptionsBuilder::new().all(true).build();
        let containers = self
            .docker()?
            .list_containers(Some(options))
            .await
            .map_err(|e| DomainError::external("docker", e))?;
        for container in containers {
            if container
                .labels
                .as_ref()
                .and_then(|labels| labels.get("com.docker.compose.project"))
                == Some(&project)
            {
                continue;
            }
            for source in container
                .mounts
                .unwrap_or_default()
                .into_iter()
                .filter_map(|m| m.source)
            {
                let path = Path::new(&source);
                if overlaps(&paths.paths, path)
                    || tokio::fs::canonicalize(path)
                        .await
                        .is_ok_and(|p| overlaps(&paths.paths, &p))
                {
                    return Err(DomainError::Forbidden);
                }
            }
        }
        Ok(())
    }
}

fn overlaps(paths: &[PathBuf], other: &Path) -> bool {
    other.is_absolute() && paths.iter().any(|p| p.starts_with(other) || other.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protection_rejects_ancestor_and_child_mounts_but_allows_a_sibling() {
        let selected = [PathBuf::from("/data/AppData/web")];
        assert!(overlaps(&selected, Path::new("/data")));
        assert!(overlaps(&selected, Path::new("/data/AppData/web/cache")));
        assert!(!overlaps(&selected, Path::new("/data/AppData/webhook")));
    }
}
