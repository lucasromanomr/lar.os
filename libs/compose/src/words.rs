//! Splits a shell command line into words, the way a POSIX shell would for
//! the simple cases people paste: quotes, backslashes and line continuations.

use crate::ConvertError;

/// The words of `line`. Variables and globs are left as written.
pub(crate) fn split(line: &str) -> Result<Vec<String>, ConvertError> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('\n') => {}
                Some('\r') if chars.peek() == Some(&'\n') => {
                    chars.next();
                }
                Some(next) => {
                    word.push(next);
                    in_word = true;
                }
                None => {}
            },
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(ch) => word.push(ch),
                        None => return Err(ConvertError::UnclosedQuote),
                    }
                }
            }
            '"' => {
                in_word = true;
                double_quoted(&mut chars, &mut word)?;
            }
            c if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

/// Reads up to the closing `"`; a backslash only escapes `"`, `\`, `$` and `` ` ``.
fn double_quoted(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    word: &mut String,
) -> Result<(), ConvertError> {
    loop {
        match chars.next() {
            Some('"') => return Ok(()),
            Some('\\') => match chars.next() {
                Some(e @ ('"' | '\\' | '$' | '`')) => word.push(e),
                Some('\n') => {}
                Some(other) => {
                    word.push('\\');
                    word.push(other);
                }
                None => return Err(ConvertError::UnclosedQuote),
            },
            Some(ch) => word.push(ch),
            None => return Err(ConvertError::UnclosedQuote),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        split(s).unwrap()
    }

    #[test]
    fn splits_on_blanks_and_keeps_quoted_spaces() {
        assert_eq!(w("a  b\tc"), ["a", "b", "c"]);
        assert_eq!(w(r#"-e "A=b c" -e 'D=e f'"#), ["-e", "A=b c", "-e", "D=e f"]);
        assert_eq!(w(r#"x"y z"w"#), ["xy zw"]);
        assert_eq!(w("''"), [""]);
    }

    #[test]
    fn handles_escapes_and_continuations() {
        assert_eq!(w("a \\\n  b"), ["a", "b"]);
        assert_eq!(w("a \\\r\n b"), ["a", "b"]);
        assert_eq!(w(r"a\ b"), ["a b"]);
        assert_eq!(w(r#""a\"b\n""#), [r#"a"b\n"#]);
        assert_eq!(w("'a\\b'"), ["a\\b"]);
    }

    #[test]
    fn unclosed_quotes_fail() {
        assert_eq!(split("'a"), Err(ConvertError::UnclosedQuote));
        assert_eq!(split("\"a"), Err(ConvertError::UnclosedQuote));
    }
}
