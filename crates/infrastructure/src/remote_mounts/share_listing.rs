//! Pure parsers for the output of `smbclient -L //host -N -g` and `showmount -e host`.

/// Disk shares from `smbclient -g` (`Disk|Photos|comment`). Hidden and
/// administrative shares (`IPC$`, `C$`) and printers are left out.
pub(crate) fn parse_smbclient(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('|');
            match (fields.next(), fields.next()) {
                (Some("Disk"), Some(name)) if !name.is_empty() && !name.ends_with('$') => {
                    Some(name.to_owned())
                }
                _ => None,
            }
        })
        .collect()
}

/// Export paths from `showmount -e` (the first word of each line after the
/// `Export list for ...:` header).
// shortcut: showmount does not escape spaces, so an export path with a space is cut at it.
pub(crate) fn parse_showmount(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter(|l| !l.starts_with("Export list for"))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|p| p.starts_with('/'))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smbclient_disk_shares_only() {
        let out = "\
Disk|Photos|Family photos
Disk|Time Machine|
IPC|IPC$|IPC Service (Samba 4.17)
Disk|C$|Default share
Printer|HP|Office printer
Unable to connect with SMB1 -- no workgroup available
Server|NAS|
Workgroup|WORKGROUP|NAS
";
        assert_eq!(parse_smbclient(out), ["Photos", "Time Machine"]);
        assert!(parse_smbclient("").is_empty());
    }

    #[test]
    fn showmount_exports() {
        let out = "\
Export list for nas.local:
/srv/photos    192.168.1.0/24
/srv/backup    *
/              (everyone)
";
        assert_eq!(parse_showmount(out), ["/srv/photos", "/srv/backup", "/"]);
        assert!(parse_showmount("Export list for nas:\n").is_empty());
    }
}
