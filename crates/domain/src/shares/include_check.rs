use super::main_conf::{Kind, is_include_of, parse};

/// True when the `[global]` section of the `smb.conf` text `main` has an active
/// `include = <ours>` line (parameters before the first section count as global).
///
/// Comment lines (`#` or `;`) do not count; the parameter name is matched
/// without case and with any spacing around `=`, as Samba reads it.
pub fn includes_file(main: &str, ours: &str) -> bool {
    parse(main)
        .iter()
        .any(|line| line.in_global && matches!(&line.kind, Kind::Param(p) if is_include_of(p, ours)))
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
        assert!(includes_file("[GLOBAL]\nINCLUDE=/etc/samba/lar.conf", OURS));
        assert!(includes_file("\tInclude   =   /etc/samba/lar.conf   ", OURS));
        assert!(includes_file(
            "[global]\r\ninclude = \\\r\n /etc/samba/lar.conf\r\n",
            OURS
        ));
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

    #[test]
    fn only_the_global_section_counts() {
        assert!(!includes_file(
            "[global]\n   workgroup = HOME\n[homes]\n   include = /etc/samba/lar.conf\n",
            OURS
        ));
    }
}
