//! The steps install and update share to honour the user's consent: what a
//! file asks for, what the user accepted for an installed app, and keeping a
//! newly accepted file with its digest.

use lar_domain::DomainError;
use lar_domain::apps::{Accepted, AppId, ComposeDigest, ComposeFile, Permissions, needs_consent};

use super::AppsRuntime;
use super::update_app::current_file;

/// What one file asks for and whether the user must allow it first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentCheck {
    /// The powers the file asks for.
    pub permissions: Permissions,
    /// The user must approve `permissions` before the file is installed.
    pub needed: bool,
}

/// The digest of `file` exactly as LarOS writes it.
pub(super) fn digest(file: &ComposeFile) -> Result<ComposeDigest, DomainError> {
    Ok(ComposeDigest::of(&file.to_yaml()?))
}

/// What `file` asks for when it runs as app `id`.
pub(super) fn permissions(rt: &AppsRuntime, id: &AppId, file: &ComposeFile) -> Permissions {
    Permissions::of(file, &rt.files.data_dir(id), &rt.defaults.files_root)
}

/// Whether `next` needs consent before it replaces app `id`'s current file.
pub(super) async fn check_change(
    rt: &AppsRuntime,
    id: &AppId,
    next: &ComposeFile,
) -> Result<ConsentCheck, DomainError> {
    let current = current_file(rt, id).await?;
    let current_digest = digest(&current)?;
    let stored = rt
        .files
        .read_approval(id)
        .await?
        .and_then(|text| ComposeDigest::parse(&text));
    // Apps installed before approvals existed showed their permissions at
    // install: their running file counts as accepted. A stored digest that no
    // longer matches means the file changed outside LarOS: nothing counts.
    let (accepted_digest, accepted_permissions) = match stored {
        None => (current_digest, permissions(rt, id, &current)),
        Some(d) if d == current_digest => (d, permissions(rt, id, &current)),
        Some(d) => (d, Permissions::default()),
    };
    let asked = permissions(rt, id, next);
    let accepted = Accepted {
        digest: &accepted_digest,
        permissions: &accepted_permissions,
    };
    Ok(ConsentCheck {
        needed: needs_consent(&asked, &digest(next)?, Some(accepted)),
        permissions: asked,
    })
}

/// What a file for a new app asks for and whether it needs consent.
pub(super) fn check_new(
    rt: &AppsRuntime,
    id: &AppId,
    file: &ComposeFile,
) -> Result<ConsentCheck, DomainError> {
    let asked = permissions(rt, id, file);
    Ok(ConsentCheck {
        needed: needs_consent(&asked, &digest(file)?, None),
        permissions: asked,
    })
}

/// Writes `base` as the app's original file and keeps its digest as the
/// file the user accepted: every caller checked consent before its job began.
pub(super) async fn keep_base(rt: &AppsRuntime, id: &AppId, base: &ComposeFile) -> Result<(), DomainError> {
    let yaml = base.to_yaml()?;
    rt.files.write_base(id, &yaml).await?;
    rt.files
        .write_approval(id, ComposeDigest::of(&yaml).as_str())
        .await
}
