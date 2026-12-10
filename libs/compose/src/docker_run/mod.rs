//! `docker run ...` → a one-service Compose file.
//!
//! The command is split into words like a shell would, the `docker run`
//! prefix is checked, options are read until the image, and every word
//! after the image becomes the command.

mod apply;
#[cfg(test)]
mod tests;

use apply::Parsed;

use crate::flags::Flag;
use crate::service::name_from_image;
use crate::{Conversion, ConvertError, words};

/// Converts a pasted `docker run` command. Unknown options fail the whole
/// conversion and are all listed, so nothing is silently dropped.
pub fn from_docker_run(line: &str) -> Result<Conversion, ConvertError> {
    let words = words::split(line)?;
    if words.is_empty() {
        return Err(ConvertError::Empty);
    }
    let rest = skip_prefix(&words)?;
    let mut parsed = Parsed::default();
    let mut unknown = Vec::new();
    let mut iter = rest.iter().peekable();
    while let Some(word) = iter.next() {
        if word == "--" {
            parsed.service.image = iter.next().ok_or(ConvertError::MissingImage)?.clone();
            break;
        }
        if let Some(long) = word.strip_prefix("--") {
            long_option(long, &mut iter, &mut parsed, &mut unknown)?;
        } else if let Some(short) = word.strip_prefix('-').filter(|s| !s.is_empty()) {
            short_options(short, &mut iter, &mut parsed, &mut unknown)?;
        } else {
            parsed.service.image = word.clone();
            break;
        }
    }
    if !unknown.is_empty() {
        return Err(ConvertError::UnknownFlags(unknown));
    }
    if parsed.service.image.is_empty() {
        return Err(ConvertError::MissingImage);
    }
    parsed.service.command = iter.cloned().collect();
    let name = parsed.service.container_name.clone();
    let service_name = name
        .clone()
        .unwrap_or_else(|| name_from_image(&parsed.service.image));
    Ok(Conversion {
        yaml: parsed.service.to_yaml(&service_name)?,
        name: Some(service_name),
        warnings: parsed.warnings,
    })
}

/// The words after `[sudo] docker|podman [container] run`.
fn skip_prefix(words: &[String]) -> Result<&[String], ConvertError> {
    let mut rest = words;
    if rest.first().is_some_and(|w| w == "sudo") {
        rest = &rest[1..];
    }
    let Some((tool, tail)) = rest.split_first() else {
        return Err(ConvertError::NotDockerRun);
    };
    if tool != "docker" && tool != "podman" {
        return Err(ConvertError::NotDockerRun);
    }
    rest = tail;
    if rest.first().is_some_and(|w| w == "container") {
        rest = &rest[1..];
    }
    match rest.split_first() {
        Some((run, tail)) if run == "run" => Ok(tail),
        _ => Err(ConvertError::NotDockerRun),
    }
}

/// `--name value`, `--name=value` or a switch such as `--privileged`.
fn long_option(
    long: &str,
    iter: &mut Words<'_>,
    parsed: &mut Parsed,
    unknown: &mut Vec<String>,
) -> Result<(), ConvertError> {
    let (name, inline) = match long.split_once('=') {
        Some((n, v)) => (n, Some(v.to_owned())),
        None => (long, None),
    };
    let Some(flag) = Flag::long(name) else {
        unknown.push(format!("--{name}"));
        skip_guessed_value(inline.is_none(), iter);
        return Ok(());
    };
    if !flag.takes_value() {
        let on = inline.as_deref().is_none_or(|v| v != "false");
        return parsed.switch(flag, on);
    }
    let value = match inline {
        Some(v) => v,
        None => iter
            .next()
            .ok_or_else(|| ConvertError::MissingValue(format!("--{name}")))?
            .clone(),
    };
    parsed.apply(flag, &value)
}

/// `-it`, `-p 80:80`, `-p80:80`, `-dp 80:80`: switches can be grouped and the
/// last letter may take a value, glued on or as the next word.
fn short_options(
    short: &str,
    iter: &mut Words<'_>,
    parsed: &mut Parsed,
    unknown: &mut Vec<String>,
) -> Result<(), ConvertError> {
    for (at, c) in short.char_indices() {
        let Some(flag) = Flag::short(c) else {
            unknown.push(format!("-{c}"));
            skip_guessed_value(at + c.len_utf8() == short.len(), iter);
            return Ok(());
        };
        if !flag.takes_value() {
            parsed.switch(flag, true)?;
            continue;
        }
        let glued = &short[at + c.len_utf8()..];
        let glued = glued.strip_prefix('=').unwrap_or(glued);
        let value = if glued.is_empty() {
            iter.next()
                .ok_or_else(|| ConvertError::MissingValue(format!("-{c}")))?
                .clone()
        } else {
            glued.to_owned()
        };
        return parsed.apply(flag, &value);
    }
    Ok(())
}

/// The words left to read.
type Words<'a> = std::iter::Peekable<std::slice::Iter<'a, String>>;

/// Most unknown options take a value, so a following word that is not an
/// option is taken as theirs; that keeps the image and later options apart
/// so every unknown option is listed.
fn skip_guessed_value(may_take_next: bool, iter: &mut Words<'_>) {
    if may_take_next && iter.peek().is_some_and(|w| !w.starts_with('-')) {
        iter.next();
    }
}
