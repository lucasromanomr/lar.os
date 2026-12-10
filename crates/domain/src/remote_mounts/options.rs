//! Builds the `mount` source and `-o` option string. Pure, so the rules that
//! keep user values out of the option list are proven by unit tests.

use std::path::Path;

use super::{Protocol, RemoteMountSpec};
use crate::DomainError;

/// Nothing on a remote share may run as a program, act as a device node or
/// gain privileges here.
const HARDENING: [&str; 3] = ["nosuid", "nodev", "noexec"];
/// SMB: give up on a dead server instead of hanging callers, and notice a
/// lost connection within about `2 * echo_interval` seconds.
const SMB_TIMEOUTS: [&str; 2] = ["soft", "echo_interval=10"];
/// NFS: fail requests after `timeo` (tenths of a second) times `retrans`
/// instead of retrying forever, and don't keep retrying the mount itself.
const NFS_TIMEOUTS: [&str; 4] = ["soft", "timeo=100", "retrans=2", "retry=0"];

/// `//host/share` for SMB, `host:/export` for NFS.
///
/// [`Host`](super::Host) holds no `/` or `:` and [`SharePath`](super::SharePath)
/// no `,`, so the result always splits back into the same host and path.
pub fn mount_source(spec: &RemoteMountSpec) -> String {
    match spec.protocol {
        Protocol::Smb { .. } => format!("//{}/{}", spec.host, spec.share),
        Protocol::Nfs { .. } => format!("{}:{}", spec.host, spec.share),
    }
}

/// The value of `mount -o` for `spec`.
///
/// No user-typed text goes in: versions are enums, the username and password
/// live in the credentials file, and `credentials` is a path chosen by the
/// server. That path is still checked, because a `,` in it would start a new
/// option. `credentials` is ignored for NFS and for SMB guest access.
pub fn mount_options(spec: &RemoteMountSpec, credentials: Option<&Path>) -> Result<String, DomainError> {
    let mut opts: Vec<String> = vec![if spec.read_only { "ro" } else { "rw" }.to_owned()];
    opts.extend(HARDENING.iter().map(|s| (*s).to_owned()));
    match &spec.protocol {
        Protocol::Smb { login, version } => {
            opts.extend(SMB_TIMEOUTS.iter().map(|s| (*s).to_owned()));
            opts.push("iocharset=utf8".to_owned());
            if let Some(v) = version {
                opts.push(format!("vers={}", v.as_str()));
            }
            match (login, credentials) {
                (Some(_), Some(path)) => {
                    let path = path
                        .to_str()
                        .filter(|p| !p.contains(',') && !p.chars().any(char::is_control))
                        .ok_or_else(|| {
                            DomainError::Invalid("the credentials file path cannot be passed to mount".into())
                        })?;
                    opts.push(format!("credentials={path}"));
                }
                (Some(_), None) => {
                    return Err(DomainError::Invalid(
                        "an SMB login needs a credentials file".into(),
                    ));
                }
                (None, _) => opts.push("guest".to_owned()),
            }
        }
        Protocol::Nfs { version } => {
            opts.extend(NFS_TIMEOUTS.iter().map(|s| (*s).to_owned()));
            if let Some(v) = version {
                opts.push(format!("vers={}", v.as_str()));
            }
        }
    }
    Ok(opts.join(","))
}

#[cfg(test)]
mod tests {
    use super::super::{RemoteMountInput, Secret, ShareKind};
    use super::*;

    fn smb(username: Option<&str>, password: &str) -> RemoteMountSpec {
        RemoteMountSpec::parse(RemoteMountInput {
            name: "NAS".into(),
            kind: ShareKind::Smb,
            host: "nas.local".into(),
            share: "Photos".into(),
            username: username.map(Into::into),
            password: username.map(|_| Secret::parse(password).unwrap()),
            version: Some("3.1.1".into()),
            read_only: true,
            auto_mount: false,
        })
        .unwrap()
    }

    fn nfs() -> RemoteMountSpec {
        RemoteMountSpec::parse(RemoteMountInput {
            name: "NAS".into(),
            kind: ShareKind::Nfs,
            host: "192.168.1.20".into(),
            share: "/srv/photos/".into(),
            username: None,
            password: None,
            version: Some("4.2".into()),
            read_only: false,
            auto_mount: false,
        })
        .unwrap()
    }

    #[test]
    fn smb_with_login_uses_the_credentials_file() {
        let o = mount_options(
            &smb(Some("lucas"), "pw"),
            Some(Path::new("/var/lib/lar/remote-mounts/1.cred")),
        )
        .unwrap();
        assert_eq!(
            o,
            "ro,nosuid,nodev,noexec,soft,echo_interval=10,iocharset=utf8,vers=3.1.1,\
             credentials=/var/lib/lar/remote-mounts/1.cred"
        );
        assert_eq!(mount_source(&smb(None, "")), "//nas.local/Photos");
    }

    #[test]
    fn smb_without_login_is_guest() {
        let o = mount_options(&smb(None, ""), Some(Path::new("/x"))).unwrap();
        assert!(o.ends_with(",guest"), "{o}");
        assert!(!o.contains("credentials"));
    }

    #[test]
    fn nfs_is_soft_with_timeouts() {
        let spec = nfs();
        assert_eq!(
            mount_options(&spec, None).unwrap(),
            "rw,nosuid,nodev,noexec,soft,timeo=100,retrans=2,retry=0,vers=4.2"
        );
        assert_eq!(mount_source(&spec), "192.168.1.20:/srv/photos");
    }

    #[test]
    fn user_values_never_reach_the_option_list() {
        // Commas, equals signs and option names in the password and username stay out.
        let tricky = smb(Some("lucas"), "x,uid=0,setuid,exec=,credentials=/etc/shadow");
        let o = mount_options(&tricky, Some(Path::new("/d/1.cred"))).unwrap();
        let expected = mount_options(&smb(Some("lucas"), "pw"), Some(Path::new("/d/1.cred"))).unwrap();
        assert_eq!(o, expected);
        let parts: Vec<&str> = o.split(',').collect();
        assert_eq!(parts.len(), 9);
        for bad in ["uid=0", "setuid", "exec", "suid", "dev"] {
            assert!(!parts.contains(&bad), "{bad}");
        }
        assert!(!o.contains("lucas") && !o.contains("x,uid"));
    }

    #[test]
    fn values_that_could_inject_are_rejected_before_any_option_is_built() {
        for (host, share) in [
            ("nas,uid=0", "Photos"),
            ("nas", "Photos,uid=0"),
            ("nas", "Photos\nuid=0"),
            ("-oexec", "Photos"),
        ] {
            let r = RemoteMountSpec::parse(RemoteMountInput {
                name: "NAS".into(),
                kind: ShareKind::Smb,
                host: host.into(),
                share: share.into(),
                username: None,
                password: None,
                version: None,
                read_only: false,
                auto_mount: false,
            });
            assert!(r.is_err(), "{host} {share}");
        }
        for user in ["a,uid=0", "a=b", "a\nb"] {
            let r = RemoteMountSpec::parse(RemoteMountInput {
                name: "NAS".into(),
                kind: ShareKind::Smb,
                host: "nas".into(),
                share: "Photos".into(),
                username: Some(user.into()),
                password: None,
                version: None,
                read_only: false,
                auto_mount: false,
            });
            assert!(r.is_err(), "{user:?}");
        }
    }

    #[test]
    fn a_credentials_path_with_a_comma_is_refused() {
        let spec = smb(Some("lucas"), "pw");
        assert!(mount_options(&spec, Some(Path::new("/data,uid=0/1.cred"))).is_err());
        assert!(mount_options(&spec, None).is_err());
    }
}
