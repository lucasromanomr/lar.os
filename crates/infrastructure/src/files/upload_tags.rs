//! Keep rules on the folder. Only a completed upload's open descriptor receives a colour.
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{FileName, RelativePath, Tags, UploadTagRules, UploadTagScope, UploadTagStore};
use rustix::fs::{Mode, OFlags, open};
use xattr::FileExt;

use super::LocalFileStore;
use super::xattr_tag_store::{ATTRIBUTE, read};

fn key(scope: UploadTagScope) -> String {
    match scope {
        UploadTagScope::Owner => "user.lar.upload-tags".into(),
        UploadTagScope::Member(id) => format!("user.lar.upload-tags.{id}"),
    }
}

fn failure(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("automatic upload tags", e)
}

fn disk_error(e: io::Error) -> DomainError {
    match e.kind() {
        io::ErrorKind::Unsupported | io::ErrorKind::PermissionDenied => {
            DomainError::conflict("tags_unsupported", "this folder cannot store upload tags")
        }
        _ => failure(e),
    }
}

fn directory(path: &Path) -> Result<File, DomainError> {
    open(
        path,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(failure)
}

fn load(dir: &File, scope: UploadTagScope) -> Result<UploadTagRules, DomainError> {
    let Some(bytes) = dir.get_xattr(key(scope)).map_err(disk_error)? else {
        return Ok(UploadTagRules::default());
    };
    let rules: Vec<(&str, &str)> = serde_json::from_slice(&bytes).map_err(failure)?;
    UploadTagRules::parse(rules)
}

impl LocalFileStore {
    /// Only upload endpoints opt in. Saving text, creating copies and other writes stay manual.
    pub fn for_uploads(&self, scope: Option<UploadTagScope>) -> Self {
        Self {
            jail: self.jail.clone(),
            upload_scope: scope,
        }
    }

    pub(super) fn allowed_scope(&self, dir: &RelativePath, real: &Path) -> Option<UploadTagScope> {
        self.upload_scope
            .filter(|scope| scope.allows(dir) && self.jail.is_literal(dir, real))
    }

    async fn rule_folder(&self, dir: &RelativePath) -> Result<(PathBuf, UploadTagScope), DomainError> {
        let real = self.jail.real_dir(dir).await?;
        let scope = self.allowed_scope(dir, &real).ok_or(DomainError::Forbidden)?;
        Ok((real, scope))
    }
}

#[async_trait]
impl UploadTagStore for LocalFileStore {
    async fn rules(&self, dir: &RelativePath) -> Result<UploadTagRules, DomainError> {
        let (real, scope) = self.rule_folder(dir).await?;
        tokio::task::spawn_blocking(move || load(&directory(&real)?, scope))
            .await
            .map_err(failure)?
    }

    async fn replace_rules(&self, dir: &RelativePath, rules: &UploadTagRules) -> Result<(), DomainError> {
        let (real, scope) = self.rule_folder(dir).await?;
        let entries: Vec<_> = rules.entries().iter().map(|(e, c)| (e, c.as_str())).collect();
        let remove = entries.is_empty();
        let bytes = serde_json::to_vec(&entries).map_err(failure)?;
        tokio::task::spawn_blocking(move || {
            let folder = directory(&real)?;
            let key = key(scope);
            if remove {
                if folder.get_xattr(&key).map_err(disk_error)?.is_some() {
                    folder.remove_xattr(key).map_err(disk_error)?;
                }
                Ok(())
            } else {
                folder.set_xattr(key, &bytes).map_err(disk_error)
            }
        })
        .await
        .map_err(failure)?
    }
}

/// On a blocking worker, after receiving the last byte, before atomic publication.
/// A missing attribute or an unsupported disk must never reject a completed upload.
pub(crate) fn apply(
    folder: &File,
    file: &File,
    name: &FileName,
    scope: UploadTagScope,
    previous: Option<&Path>,
) {
    let result = load(folder, scope).and_then(|rules| {
        let Some(color) = rules.matching(name) else {
            return Ok(());
        };
        let old = previous.map(read).unwrap_or_default();
        let merged = Tags::new(old.colors().iter().copied().chain([color]));
        file.set_xattr(ATTRIBUTE, merged.to_stored().as_bytes())
            .map_err(disk_error)
    });
    match result {
        Ok(())
        | Err(DomainError::Rule {
            code: "tags_unsupported",
            ..
        }) => {}
        Err(error) => tracing::warn!(%error, "could not apply automatic upload tags"),
    }
}

/// The staged file has a private parent, so read the rule from its actual destination folder.
pub(super) fn tag_staged(to: &Path, file: &File, name: &FileName, scope: UploadTagScope, replacing: bool) {
    if let Some(parent) = to.parent()
        && let Ok(folder) = directory(parent)
    {
        apply(&folder, file, name, scope, replacing.then_some(to));
    }
}

#[cfg(test)]
#[path = "upload_tags_tests.rs"]
mod tests;
