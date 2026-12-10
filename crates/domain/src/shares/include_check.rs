/// True when the `smb.conf` text `main` has an active `include = <ours>` line.
///
/// Comment lines (`#` or `;`) do not count; the parameter name is matched
/// without case and with any spacing around `=`, as Samba reads it. LarOS only
/// checks this and reports it; it never edits the user's `smb.conf`.
pub fn includes_file(main: &str, ours: &str) -> bool {
    main.lines().any(|line| {
        let line = line.trim();
        if line.starts_with('#') || line.starts_with(';') {
            return false;
        }
        let Some((key, value)) = line.split_once('=') else {
            return false;
        };
        key.trim().eq_ignore_ascii_case("include") && value.trim() == ours
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = "/etc/samba/lar.conf";

    #[test]
    fn finds_the_include_with_any_spacing_and_case() {
        assert!(includes_file(
            "[global]\n   include = /etc/samba/lar.conf\n",
            OURS
        ));
        assert!(includes_file("[global]\nINCLUDE=/etc/samba/lar.conf", OURS));
        assert!(includes_file("\tInclude   =   /etc/samba/lar.conf   ", OURS));
    }

    #[test]
    fn ignores_comments_other_files_and_other_parameters() {
        assert!(!includes_file("# include = /etc/samba/lar.conf", OURS));
        assert!(!includes_file("; include = /etc/samba/lar.conf", OURS));
        assert!(!includes_file("include = /etc/samba/other.conf", OURS));
        assert!(!includes_file("comment = include = /etc/samba/lar.conf", OURS));
        assert!(!includes_file("include = /etc/samba/lar.conf.bak", OURS));
        assert!(!includes_file("", OURS));
    }
}
