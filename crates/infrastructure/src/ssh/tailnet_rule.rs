//! The `sshd` rule that refuses sign-ins from outside the tailnet, and the
//! check that `sshd` really applies it.

/// LarOS's file in `sshd_config.d`. Debian and Raspberry Pi OS include that
/// directory at the top of `sshd_config`; a `Match` block in an included file
/// ends with the file, so this rule never swallows the owner's own lines.
///
/// Tailscale gives each device an address in `100.64.0.0/10` and
/// `fd7a:115c:a1e0::/48`; loopback stays allowed so tools on the server itself
/// (a tunnel, the LarOS terminal running `ssh localhost`) keep working.
/// Inside `Match Address` the list is read left to right and a negated entry
/// that matches ends the check with "no match", so these addresses skip the
/// block and every other one gets `DenyUsers *`.
pub(super) const RULE: &str = "\
# Written by LarOS (Settings > Advanced > SSH): sign-ins only from the tailnet.
# LarOS rewrites or deletes this file; turn the option off there instead of editing it.
Match Address 0.0.0.0/0,::/0,!100.64.0.0/10,!fd7a:115c:a1e0::/48,!127.0.0.0/8,!::1
    DenyUsers *
";

/// `sshd -T -C` connection facts for an address outside the tailnet
/// (`192.0.2.1`, reserved for documentation) and for one inside it.
pub(super) const OUTSIDE: &str = "user=lar-check,host=lar-check,addr=192.0.2.1";
pub(super) const INSIDE: &str = "user=lar-check,host=lar-check,addr=100.100.100.100";

/// Whether `sshd -T` output refuses every user.
pub(super) fn denies_everyone(sshd_t: &str) -> bool {
    sshd_t
        .lines()
        .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["denyusers", "*"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_effective_deny_list() {
        assert!(denies_everyone("port 22\ndenyusers *\npermitrootlogin no\n"));
        assert!(!denies_everyone("port 22\ndenyusers bob\n"));
        assert!(!denies_everyone("port 22\n"));
    }

    #[test]
    fn the_rule_lists_both_tailnet_ranges() {
        assert!(RULE.contains("!100.64.0.0/10"));
        assert!(RULE.contains("!fd7a:115c:a1e0::/48"));
    }
}
