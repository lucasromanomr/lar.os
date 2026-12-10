//! Which shares a new include file takes away or changes, so the connections
//! that still use the old rules can be closed.

use std::collections::HashMap;

/// Splits a rendered include file into its share sections, by name.
/// `[global]` is not a share and is left out.
fn sections(text: &str) -> HashMap<&str, &str> {
    let mut out = HashMap::new();
    let mut rest = text;
    while let Some(start) = rest.find("\n[") {
        let body = &rest[start + 2..];
        let Some(close) = body.find("]\n") else { break };
        let name = &body[..close];
        let end = body[close..].find("\n[").map_or(body.len(), |i| close + i);
        if name != "global" {
            out.insert(name, &body[close..end]);
        }
        rest = &body[end..];
    }
    out
}

/// Names of the shares in `old` that are gone from `new` or read differently
/// there. Samba keeps serving open connections with the rules they started
/// with, so these are the shares whose connections must be closed.
pub fn changed_sections(old: &str, new: &str) -> Vec<String> {
    let new = sections(new);
    let mut out: Vec<String> = sections(old)
        .into_iter()
        .filter(|(name, body)| new.get(name) != Some(body))
        .map(|(name, _)| name.to_owned())
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "# header\n\n[global]\n   map to guest = Bad User\n\n[Media]\n   path = /DATA/Media\n   read only = no\n\n[Docs]\n   path = /DATA/Docs\n\n[Old]\n   path = /DATA/Old\n\n[global]\n";

    #[test]
    fn finds_removed_and_changed_shares() {
        let new = "# header\n\n[Media]\n   path = /DATA/Media\n   read only = yes\n\n[Docs]\n   path = /DATA/Docs\n\n[global]\n";
        assert_eq!(changed_sections(OLD, new), ["Media", "Old"]);
    }

    #[test]
    fn same_text_changes_nothing() {
        assert!(changed_sections(OLD, OLD).is_empty());
        assert!(changed_sections("# header\n", OLD).is_empty());
    }
}
