use std::fmt::Write as _;

use super::{ConfigValue, ShareSpec, TimeMachine};

/// A share with its folder resolved to an absolute path on this machine.
#[derive(Debug, Clone)]
pub struct ResolvedShare {
    pub spec: ShareSpec,
    pub path: ConfigValue,
}

/// The Time Machine destination with its folder resolved to an absolute path.
#[derive(Debug, Clone)]
pub struct ResolvedTimeMachine {
    pub time_machine: TimeMachine,
    pub path: ConfigValue,
}

/// Renders LarOS's whole Samba include file. Pure: the same input gives the same
/// text, so the file can be rebuilt from the database at any time.
///
/// Every value comes from a validated type ([`super::ShareName`],
/// [`ConfigValue`], usernames), so nothing here can add a line or a section.
///
/// Files under the files root belong to root (LarOS runs as root), so shares
/// act as root (`force user`) once Samba has checked who signed in; who may
/// sign in is limited by `valid users`. Guests can only read.
pub fn render_config(shares: &[ResolvedShare], time_machine: Option<&ResolvedTimeMachine>) -> String {
    let mut out = String::from(
        "# Managed by LarOS: rewritten from LarOS's database on every change. Do not edit.\n\
         # smb.conf must include it from its [global] section.\n",
    );
    let time_machine = time_machine.filter(|tm| tm.time_machine.enabled());
    let guests = shares.iter().any(|s| s.spec.guest_access());
    if guests || time_machine.is_some() {
        // A [global] header of its own keeps these global wherever the include sits.
        out.push_str("\n[global]\n");
        if guests {
            // Guests need unknown names mapped to the guest account.
            line(&mut out, "map to guest", "Bad User");
        }
        if time_machine.is_some() {
            // Macs negotiate Apple extensions on their first connection, whichever
            // share that is, so the module is loaded for every share.
            line(&mut out, "vfs objects", MAC_MODULES);
            line(&mut out, "fruit:aapl", "yes");
        }
    }
    for share in shares {
        render_share(&mut out, share);
    }
    if let Some(tm) = time_machine {
        render_time_machine(&mut out, tm);
    }
    if !shares.is_empty() || time_machine.is_some() {
        // Samba pastes the include in place: whatever smb.conf has after the
        // `include` line must land in [global] again, not in the last share.
        out.push_str(
            "
[global]
",
        );
    }
    out
}

/// Samba modules that serve macOS clients well (names, metadata, resource forks).
const MAC_MODULES: &str = "catia fruit streams_xattr";

fn render_share(out: &mut String, share: &ResolvedShare) {
    let spec = &share.spec;
    section(out, spec.name().as_str(), share.path.as_str());
    let users = join(spec.users());
    if spec.guest_access() {
        line(out, "guest ok", "yes");
        line(out, "read only", "yes");
        let writers = if spec.read_only() { "" } else { users.as_str() };
        line(out, "write list", writers);
    } else {
        line(out, "guest ok", "no");
        line(out, "read only", yes_no(spec.read_only()));
        line(out, "valid users", &users);
        // A `write list` in smb.conf's [global] would beat `read only`.
        line(out, "write list", "");
    }
    ownership(out);
}

fn render_time_machine(out: &mut String, resolved: &ResolvedTimeMachine) {
    let tm = &resolved.time_machine;
    section(out, tm.name().as_str(), resolved.path.as_str());
    line(out, "guest ok", "no");
    line(out, "read only", "no");
    line(out, "valid users", &join(tm.users()));
    line(out, "write list", "");
    ownership(out);
    line(out, "vfs objects", MAC_MODULES);
    line(out, "fruit:time machine", "yes");
    if let Some(gb) = tm.quota_gb() {
        line(out, "fruit:time machine max size", &format!("{gb}G"));
    }
}

fn section(out: &mut String, name: &str, path: &str) {
    let _ = write!(out, "\n[{name}]\n");
    line(out, "path", path);
    line(out, "browseable", "yes");
}

/// Same owner and modes as files written by LarOS itself; links stay inside the share.
fn ownership(out: &mut String) {
    line(out, "force user", "root");
    line(out, "force group", "root");
    line(out, "create mask", "0664");
    line(out, "directory mask", "0775");
    line(out, "wide links", "no");
}

fn line(out: &mut String, key: &str, value: &str) {
    if value.is_empty() {
        let _ = writeln!(out, "   {key} =");
    } else {
        let _ = writeln!(out, "   {key} = {value}");
    }
}

fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

fn join(users: &[crate::auth::Username]) -> String {
    users.iter().map(|u| u.as_str()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Username;
    use crate::files::RelativePath;
    use crate::shares::ShareName;

    fn share(name: &str, path: &str, read_only: bool, guest: bool, users: &[&str]) -> ResolvedShare {
        ResolvedShare {
            spec: ShareSpec::new(
                ShareName::parse(name).unwrap(),
                RelativePath::parse(path).unwrap(),
                read_only,
                guest,
                users.iter().map(|u| Username::parse(u).unwrap()).collect(),
            )
            .unwrap(),
            path: ConfigValue::parse(&format!("/DATA/{path}")).unwrap(),
        }
    }

    fn time_machine(enabled: bool, quota: Option<u32>) -> ResolvedTimeMachine {
        ResolvedTimeMachine {
            time_machine: TimeMachine::new(
                enabled,
                ShareName::time_machine(),
                RelativePath::parse("Backups/TM").unwrap(),
                quota,
                vec![Username::parse("lucas").unwrap()],
            )
            .unwrap(),
            path: ConfigValue::parse("/DATA/Backups/TM").unwrap(),
        }
    }

    const HEADER: &str = "# Managed by LarOS: rewritten from LarOS's database on every change. Do not edit.\n\
                          # smb.conf must include it from its [global] section.\n";

    #[test]
    fn nothing_to_share_is_just_the_header() {
        assert_eq!(render_config(&[], None), HEADER);
        assert_eq!(render_config(&[], Some(&time_machine(false, Some(10)))), HEADER);
    }

    #[test]
    fn private_shares() {
        let text = render_config(
            &[
                share("Media", "Media", false, false, &["lucas", "ana"]),
                share("Docs", "Docs and Notes", true, false, &["lucas"]),
            ],
            None,
        );
        let expected = format!(
            "{HEADER}
[Media]
   path = /DATA/Media
   browseable = yes
   guest ok = no
   read only = no
   valid users = lucas ana
   write list =
   force user = root
   force group = root
   create mask = 0664
   directory mask = 0775
   wide links = no

[Docs]
   path = /DATA/Docs and Notes
   browseable = yes
   guest ok = no
   read only = yes
   valid users = lucas
   write list =
   force user = root
   force group = root
   create mask = 0664
   directory mask = 0775
   wide links = no

[global]
"
        );
        assert_eq!(text, expected);
    }

    #[test]
    fn read_only_guest_share_clears_an_inherited_write_list() {
        let text = render_config(&[share("Public", "Public", true, true, &["lucas"])], None);
        assert!(text.contains("   read only = yes\n   write list =\n"));
    }

    #[test]
    fn guest_shares_are_read_only_for_guests() {
        let text = render_config(
            &[
                share("Public", "Public", false, true, &["lucas"]),
                share("Open", "Open", false, true, &[]),
            ],
            None,
        );
        let expected = format!(
            "{HEADER}
[global]
   map to guest = Bad User

[Public]
   path = /DATA/Public
   browseable = yes
   guest ok = yes
   read only = yes
   write list = lucas
   force user = root
   force group = root
   create mask = 0664
   directory mask = 0775
   wide links = no

[Open]
   path = /DATA/Open
   browseable = yes
   guest ok = yes
   read only = yes
   write list =
   force user = root
   force group = root
   create mask = 0664
   directory mask = 0775
   wide links = no

[global]
"
        );
        assert_eq!(text, expected);
        assert!(!text.contains("valid users"), "guests are not in any user list");
    }

    #[test]
    fn time_machine_with_quota() {
        let text = render_config(&[], Some(&time_machine(true, Some(500))));
        let expected = format!(
            "{HEADER}
[global]
   vfs objects = catia fruit streams_xattr
   fruit:aapl = yes

[Time Machine]
   path = /DATA/Backups/TM
   browseable = yes
   guest ok = no
   read only = no
   valid users = lucas
   write list =
   force user = root
   force group = root
   create mask = 0664
   directory mask = 0775
   wide links = no
   vfs objects = catia fruit streams_xattr
   fruit:time machine = yes
   fruit:time machine max size = 500G

[global]
"
        );
        assert_eq!(text, expected);
        let unlimited = render_config(&[], Some(&time_machine(true, None)));
        assert!(!unlimited.contains("max size"));
    }

    #[test]
    fn guests_and_time_machine_share_one_global_section() {
        let text = render_config(
            &[share("Open", "Open", true, true, &[])],
            Some(&time_machine(true, None)),
        );
        // One for the settings, one closing the file.
        assert_eq!(text.matches("\n[global]\n").count(), 2);
        assert!(text.ends_with("\n[global]\n"));
        assert!(text.contains(
            "[global]\n   map to guest = Bad User\n   vfs objects = catia fruit streams_xattr\n   fruit:aapl = yes\n"
        ));
    }

    #[test]
    fn hostile_names_and_paths_cannot_add_lines_or_sections() {
        // The types refuse them before they can reach the renderer.
        assert!(ShareName::parse("x]\n[global]").is_err());
        assert!(ConfigValue::parse("/DATA/x\n   path = /").is_err());
        assert!(ConfigValue::parse("/DATA/x\\").is_err());
        // What they allow renders as exactly one line per value.
        let text = render_config(
            &[share(
                "A b-c_d",
                "weird [dir] = ; # name",
                false,
                false,
                &["lucas"],
            )],
            None,
        );
        assert!(text.contains("\n[A b-c_d]\n   path = /DATA/weird [dir] = ; # name\n"));
        // The share and the closing [global].
        assert_eq!(text.matches("\n[").count(), 2);
        assert_eq!(
            text.lines()
                .filter(|l| l.trim_start().starts_with("path"))
                .count(),
            1
        );
    }
}
