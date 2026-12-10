use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::remote_mounts::{Host, ShareBrowser, ShareKind};

use super::share_listing::{parse_showmount, parse_smbclient};
use crate::disks::command::{Finished, run};

/// A host that does not answer within this time is reported as unreachable.
const LIMIT: Duration = Duration::from_secs(15);

/// [`ShareBrowser`] with `smbclient` (anonymous) and `showmount`.
#[derive(Debug, Default)]
pub struct CommandShareBrowser;

/// The first line a failed tool printed, for the user.
fn reason(out: &Finished) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout);
    out.stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no answer")
        .to_owned()
}

#[async_trait]
impl ShareBrowser for CommandShareBrowser {
    async fn browse(&self, kind: ShareKind, host: &Host) -> Result<Vec<String>, DomainError> {
        // `Host` never starts with `-`, so it cannot be read as a flag.
        let out = match kind {
            ShareKind::Smb => {
                let unc = format!("//{host}");
                run("smbclient", ["-L", unc.as_str(), "-N", "-g"], LIMIT).await
            }
            ShareKind::Nfs => run("showmount", ["-e", host.as_str()], LIMIT).await,
        }
        .map_err(|e| match e {
            // A timeout is the host's fault, not the server's: tell the user.
            DomainError::External { reason, .. } => {
                DomainError::Invalid(format!("could not list the shares of {host}: {reason}"))
            }
            other => other,
        })?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let shares = match kind {
            ShareKind::Smb => parse_smbclient(&stdout),
            ShareKind::Nfs => parse_showmount(&stdout),
        };
        // smbclient exits non-zero when only the SMB1 workgroup listing fails; shares found still count.
        if shares.is_empty() && out.code != Some(0) {
            return Err(DomainError::Invalid(format!(
                "could not list the shares of {host}: {}",
                reason(&out)
            )));
        }
        Ok(shares)
    }
}
