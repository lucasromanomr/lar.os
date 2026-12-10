use super::includes_file;
use super::main_conf::{Kind, Line, parse};

/// The `smb.conf` text `main` with `include = <ours>` added as the last line of
/// its `[global]` section, or `None` when `[global]` already includes it.
///
/// The include goes after the section's last parameter, because Samba keeps
/// reading in whatever section the included file ended in: a global parameter
/// after it would land in LarOS's last share. Without a `[global]` section, one
/// is created after any parameters that come before the first section (they are
/// global too), which is the top of a usual file. Nothing else changes: other
/// sections, comments, includes of other files and line endings (`\r\n` is kept)
/// stay as they are.
pub fn with_include(main: &str, ours: &str) -> Option<String> {
    if includes_file(main, ours) {
        return None;
    }
    let eol = if main.contains("\r\n") { "\r\n" } else { "\n" };
    let entry = format!("   include = {ours}{eol}");
    let lines = parse(main);
    let first_header = lines.iter().position(|l| l.kind == Kind::Header);
    let global = lines.iter().position(|l| l.kind == Kind::Header && l.in_global);
    let (at, text) = match global {
        Some(header) => {
            let end = lines[header + 1..]
                .iter()
                .position(|l| l.kind == Kind::Header)
                .map_or(lines.len(), |n| header + 1 + n);
            (
                after_last_param(&lines[header..end]).unwrap_or(lines[header].end),
                entry,
            )
        }
        None => {
            let leading = &lines[..first_header.unwrap_or(lines.len())];
            let at = after_last_param(leading).unwrap_or(0);
            (
                at,
                format!(
                    "[global]{eol}{entry}{}",
                    if at == 0 && !main.is_empty() { eol } else { "" }
                ),
            )
        }
    };
    let mut out = String::with_capacity(main.len() + text.len() + eol.len());
    out.push_str(&main[..at]);
    if at > 0 && !main[..at].ends_with('\n') {
        out.push_str(eol);
    }
    out.push_str(&text);
    out.push_str(&main[at..]);
    Some(out)
}

/// Where the last parameter of `lines` ends.
fn after_last_param(lines: &[Line]) -> Option<usize> {
    lines
        .iter()
        .rev()
        .find(|l| matches!(l.kind, Kind::Param(_)))
        .map(|l| l.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = "/var/lib/lar/samba/lar.conf";

    /// The shape of Debian's stock `smb.conf`: a long `[global]` with comment
    /// blocks and commented-out options, a banner, then the share sections.
    const DEBIAN: &str = "\
# This is the main Samba configuration file. See smb.conf(5) for help.
#
# Lines starting with '#' are comments; lines starting with ';' are
# disabled examples.

#======================= Global Settings =======================

[global]

## Browsing/Identification ###

# The workgroup this server belongs to
   workgroup = WORKGROUP

#### Networking ####

;   interfaces = 127.0.0.0/8 eth0
;   bind interfaces only = yes

#### Debugging/Accounting ####

   log file = /var/log/samba/log.%m
   max log size = 1000
   logging = file
   panic action = /usr/share/samba/panic-action %d

####### Authentication #######

   server role = standalone server
   obey pam restrictions = yes
   unix password sync = yes
   passwd program = /usr/bin/passwd %u
   passwd chat = *Enter\\snew\\s*\\spassword:* %n\\n *Retype\\snew\\s*\\spassword:* %n\\n *password\\supdated\\ssuccessfully* .
   pam password change = yes
   map to guest = bad user

############ Misc ############

;   include = /home/samba/etc/smb.conf.%m
   usershare allow guests = yes

#======================= Share Definitions =======================

[homes]
   comment = Home Directories
   browseable = no
   read only = yes

[printers]
   comment = All Printers
   path = /var/tmp
   printable = yes
";

    #[test]
    fn debian_default_gets_the_line_after_the_last_global_parameter() {
        let out = with_include(DEBIAN, OURS).unwrap();
        let expected = DEBIAN.replace(
            "   usershare allow guests = yes\n",
            "   usershare allow guests = yes\n   include = /var/lib/lar/samba/lar.conf\n",
        );
        assert_eq!(out, expected);
        assert!(includes_file(&out, OURS));
        assert_eq!(with_include(&out, OURS), None, "a second run changes nothing");
    }

    #[test]
    fn an_equivalent_line_anywhere_in_global_is_enough() {
        for text in [
            "[global]\n  INCLUDE=/var/lib/lar/samba/lar.conf\n   workgroup = X\n[homes]\n",
            "include = /var/lib/lar/samba/lar.conf\n[global]\n   workgroup = X\n",
            "[global]\n   a = 1\n[homes]\n   b = 2\n[Global]\n   include   =   /var/lib/lar/samba/lar.conf  \n",
        ] {
            assert_eq!(with_include(text, OURS), None, "{text}");
        }
    }

    #[test]
    fn a_commented_or_misplaced_include_does_not_count() {
        let text = "[global]\n#   include = /var/lib/lar/samba/lar.conf\n   a = 1\n[homes]\n   include = /var/lib/lar/samba/lar.conf\n";
        let out = with_include(text, OURS).unwrap();
        assert_eq!(
            out,
            "[global]\n#   include = /var/lib/lar/samba/lar.conf\n   a = 1\n   include = /var/lib/lar/samba/lar.conf\n[homes]\n   include = /var/lib/lar/samba/lar.conf\n"
        );
    }

    #[test]
    fn keeps_includes_of_other_files() {
        let text = "[global]\n   include = /etc/samba/homeio.conf\n   a = 1\n";
        assert_eq!(
            with_include(text, OURS).unwrap(),
            "[global]\n   include = /etc/samba/homeio.conf\n   a = 1\n   include = /var/lib/lar/samba/lar.conf\n"
        );
    }

    #[test]
    fn a_file_without_global_gets_one_at_the_top() {
        let text = "# my shares\n[data]\n   path = /srv\n";
        assert_eq!(
            with_include(text, OURS).unwrap(),
            "[global]\n   include = /var/lib/lar/samba/lar.conf\n\n# my shares\n[data]\n   path = /srv\n"
        );
        assert_eq!(
            with_include("", OURS).unwrap(),
            "[global]\n   include = /var/lib/lar/samba/lar.conf\n"
        );
    }

    #[test]
    fn global_parameters_before_any_section_stay_before_the_include() {
        let text = "workgroup = HOME\n\n[data]\n   path = /srv\n";
        assert_eq!(
            with_include(text, OURS).unwrap(),
            "workgroup = HOME\n[global]\n   include = /var/lib/lar/samba/lar.conf\n\n[data]\n   path = /srv\n"
        );
    }

    #[test]
    fn keeps_crlf_line_endings() {
        let text = "[global]\r\n   workgroup = HOME\r\n\r\n[data]\r\n   path = /srv\r\n";
        let out = with_include(text, OURS).unwrap();
        assert_eq!(
            out,
            "[global]\r\n   workgroup = HOME\r\n   include = /var/lib/lar/samba/lar.conf\r\n\r\n[data]\r\n   path = /srv\r\n"
        );
        assert!(!out.replace("\r\n", "").contains('\n'), "no bare line feeds");
    }

    #[test]
    fn goes_after_a_continued_parameter_and_a_missing_final_newline() {
        let text = "[global]\n   hosts allow = 10.0.0.0/8 \\\n      192.168.0.0/16";
        assert_eq!(
            with_include(text, OURS).unwrap(),
            "[global]\n   hosts allow = 10.0.0.0/8 \\\n      192.168.0.0/16\n   include = /var/lib/lar/samba/lar.conf\n"
        );
    }

    #[test]
    fn an_empty_global_section_gets_the_line_under_its_header() {
        let text = "[global]\n\n[data]\n   path = /srv\n";
        assert_eq!(
            with_include(text, OURS).unwrap(),
            "[global]\n   include = /var/lib/lar/samba/lar.conf\n\n[data]\n   path = /srv\n"
        );
    }

    #[test]
    fn other_sections_are_never_touched() {
        let out = with_include(DEBIAN, OURS).unwrap();
        let tail = |s: &str| s[s.find("\n#======================= Share").unwrap_or_default()..].to_owned();
        assert!(tail(DEBIAN).contains("[homes]"));
        assert_eq!(tail(&out), tail(DEBIAN));
        assert_eq!(out.matches("include = /var/lib/lar").count(), 1);
    }
}
