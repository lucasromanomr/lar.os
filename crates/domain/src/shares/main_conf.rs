//! A reader for Samba's own `smb.conf`, just deep enough to find and place the
//! `include =` line for LarOS's file. It reads the text the way Samba does:
//! `#` and `;` start comment lines, `[name]` starts a section (names without
//! case), a trailing `\` joins the next line, and parameters before the first
//! section belong to `[global]`.

/// What one logical line of `smb.conf` is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Kind {
    Blank,
    Comment,
    /// A `[section]` line.
    Header,
    /// A parameter (or any other text), with continuation lines joined.
    Param(String),
}

/// One logical line: a physical line, or several joined by `\`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Line {
    /// Byte offset where the line starts.
    pub start: usize,
    /// Byte offset just after its last line break (or the end of the text).
    pub end: usize,
    pub kind: Kind,
    /// The line is in the `[global]` section (for a header: it opens `[global]`).
    pub in_global: bool,
}

/// Splits `text` into logical lines.
pub(super) fn parse(text: &str) -> Vec<Line> {
    let physical: Vec<&str> = text.split_inclusive('\n').collect();
    let mut lines = Vec::with_capacity(physical.len());
    let mut pos = 0;
    let mut in_global = true;
    let mut rest = physical.iter();
    while let Some(first) = rest.next() {
        let start = pos;
        pos += first.len();
        let content = without_eol(first);
        let trimmed = content.trim();
        let kind = if trimmed.is_empty() {
            Kind::Blank
        } else if trimmed.starts_with('#') || trimmed.starts_with(';') {
            Kind::Comment
        } else if let Some(header) = trimmed.strip_prefix('[') {
            let name = header.split(']').next().unwrap_or_default().trim();
            in_global = name.eq_ignore_ascii_case("global");
            Kind::Header
        } else {
            let mut joined = content.to_owned();
            while let Some(cut) = continued(&joined) {
                let Some(next) = rest.next() else { break };
                pos += next.len();
                joined.truncate(cut);
                joined.push(' ');
                joined.push_str(without_eol(next));
            }
            Kind::Param(joined)
        };
        lines.push(Line {
            start,
            end: pos,
            kind,
            in_global,
        });
    }
    lines
}

/// True when the parameter `line` is `include = <ours>`, with any spacing and case of the name.
pub(super) fn is_include_of(line: &str, ours: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(key, value)| key.trim().eq_ignore_ascii_case("include") && value.trim() == ours)
}

/// Where the backslash of a continued line is (trailing whitespace allowed, as in Samba).
fn continued(line: &str) -> Option<usize> {
    let trimmed = line.trim_end();
    trimmed.ends_with('\\').then(|| trimmed.len() - 1)
}

fn without_eol(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(Kind, bool)> {
        parse(text).into_iter().map(|l| (l.kind, l.in_global)).collect()
    }

    #[test]
    fn reads_sections_comments_and_parameters() {
        let text = "a = 1\n# c\n\n[Global]\n ; x\nb = 2\n[homes]\nc = 3";
        assert_eq!(
            kinds(text),
            [
                (Kind::Param("a = 1".into()), true),
                (Kind::Comment, true),
                (Kind::Blank, true),
                (Kind::Header, true),
                (Kind::Comment, true),
                (Kind::Param("b = 2".into()), true),
                (Kind::Header, false),
                (Kind::Param("c = 3".into()), false),
            ]
        );
    }

    #[test]
    fn joins_continuation_lines_and_keeps_offsets() {
        let text = "[global]\r\n  a = x \\  \r\n  y\r\nb = 2\r\n";
        let lines = parse(text);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].kind, Kind::Param("  a = x    y".into()));
        assert_eq!(&text[lines[1].start..lines[1].end], "  a = x \\  \r\n  y\r\n");
        assert_eq!(lines[2].end, text.len());
    }

    #[test]
    fn a_continuation_on_the_last_line_ends_there() {
        assert_eq!(kinds("a = b\\"), [(Kind::Param("a = b\\".into()), true)]);
    }

    #[test]
    fn include_lines() {
        assert!(is_include_of("  INCLUDE=/x ", "/x"));
        assert!(!is_include_of("include = /x.bak", "/x"));
        assert!(!is_include_of("comment = include = /x", "/x"));
        assert!(!is_include_of("include", "/x"));
    }
}
