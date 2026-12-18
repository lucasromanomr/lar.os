//! Removes terminal styling while preserving tracing field offsets.

/// Removes CSI and OSC sequences and records the offsets of styled field names.
pub(super) fn strip(raw: &str) -> (String, Vec<usize>) {
    let mut clean = String::with_capacity(raw.len());
    let mut keys = Vec::new();
    let mut rest = raw;
    while let Some(at) = rest.find(['\x1b', '\u{009b}', '\u{009d}']) {
        clean.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(field) = rest.strip_prefix("\x1b[3m") {
            let len = key_len(field);
            if len > 0 && field[len..].starts_with("\x1b[0m") {
                keys.push(clean.len());
            }
        }
        rest = without_control(rest);
    }
    clean.push_str(rest);
    (clean, keys)
}

fn without_control(rest: &str) -> &str {
    if let Some(csi) = rest
        .strip_prefix("\x1b[")
        .or_else(|| rest.strip_prefix('\u{009b}'))
    {
        let mut bytes = csi.bytes().enumerate().peekable();
        while bytes.next_if(|(_, b)| (0x20..=0x3f).contains(b)).is_some() {}
        return match bytes.peek() {
            Some((at, 0x40..=0x7e)) => &csi[at + 1..],
            Some((at, _)) => &csi[*at..],
            None => "",
        };
    }
    if let Some(osc) = rest
        .strip_prefix("\x1b]")
        .or_else(|| rest.strip_prefix('\u{009d}'))
    {
        let Some(at) = osc.find(['\x07', '\x1b', '\u{009c}']) else {
            return "";
        };
        let tail = &osc[at..];
        return tail
            .strip_prefix("\x1b\\")
            .or_else(|| tail.strip_prefix(['\x07', '\u{009c}']))
            .unwrap_or(tail);
    }
    &rest[1..]
}

/// The length of a valid field-name prefix.
pub(super) fn key_len(text: &str) -> usize {
    if !matches!(text.as_bytes().first(), Some(b'a'..=b'z' | b'_')) {
        return 0;
    }
    text.bytes()
        .take_while(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.'))
        .count()
}
