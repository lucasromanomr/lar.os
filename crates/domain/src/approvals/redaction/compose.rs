//! Masks Compose values at their source spans, keeping the lines that describe runtime risk.

use std::{collections::BTreeSet, ops::Range};

use serde_saphyr::granit_parser::{Event, Parser, ScalarStyle, Span, StrInput, StructureStyle};

use super::{HIDDEN, key, text};

mod secret_sequences;

pub(super) fn preview(source: &str) -> Option<String> {
    if text::ambiguous(source) || source.lines().any(|line| line.starts_with('%')) {
        return None;
    }
    let mut preview = ComposePreview {
        events: Parser::new_from_str(source),
        edits: Vec::new(),
    };
    if !matches!(preview.next()?.0, Event::StreamStart { .. })
        || !matches!(preview.next()?.0, Event::DocumentStart { .. })
    {
        return None;
    }
    let (root, span) = preview.next()?;
    if !matches!(root, Event::MappingStart { .. }) {
        return None;
    }
    preview.node(root, span, Context::default(), 0)?;
    if !matches!(preview.next()?.0, Event::DocumentEnd { .. })
        || !matches!(preview.next()?.0, Event::StreamEnd { .. })
    {
        return None;
    }
    preview.finish(source)
}

#[derive(Default, Clone, Copy)]
struct Context {
    flow: bool,
    assignments: bool,
    secret_line: Option<usize>,
    location: bool,
    inspect: bool,
    driver_options: bool,
}

struct ComposePreview<'a> {
    events: Parser<'a, StrInput<'a>>,
    edits: Vec<(Range<usize>, String)>,
}

impl<'a> ComposePreview<'a> {
    fn next(&mut self) -> Option<(Event<'a>, Span)> {
        loop {
            let (event, span) = self.events.next_event()?.ok()?;
            if matches!(event, Event::Comment { .. }) {
                self.edit(span, "# [hidden]".to_owned())?;
            } else {
                return Some((event, span));
            }
        }
    }

    fn node(&mut self, event: Event<'a>, span: Span, mut ctx: Context, depth: usize) -> Option<()> {
        // The input is capped by HeldAction; also bound the stack used for nested nodes.
        if depth > 32 {
            return None;
        }
        match event {
            Event::Scalar {
                value,
                style,
                anchor_id: 0,
                tag: None,
                ..
            } => self.scalar(&value, style, span, ctx),
            Event::MappingStart {
                style,
                anchor_id: 0,
                tag: None,
                ..
            } if ctx.secret_line.is_none() => {
                ctx.flow |= style == StructureStyle::Flow;
                self.mapping(ctx, depth + 1)
            }
            Event::SequenceStart {
                style: StructureStyle::Block,
                anchor_id: 0,
                tag: None,
                ..
            } if ctx.secret_line.is_some() && !ctx.flow && !ctx.location && !ctx.assignments => {
                self.mask_block_items(depth + 1)
            }
            Event::SequenceStart {
                style: StructureStyle::Flow,
                anchor_id: 0,
                tag: None,
                ..
            } if ctx.secret_line.is_some() && !ctx.location && !ctx.assignments => {
                let span = self.inline_collection(span, depth + 1)?;
                self.edit(span, serde_json::to_string(HIDDEN).ok()?)
            }
            Event::SequenceStart {
                style,
                anchor_id: 0,
                tag: None,
                ..
            } if ctx.secret_line.is_none() => {
                ctx.flow |= style == StructureStyle::Flow;
                loop {
                    let (event, span) = self.next()?;
                    if matches!(event, Event::SequenceEnd { .. }) {
                        return Some(());
                    }
                    self.node(event, span, ctx, depth + 1)?;
                }
            }
            // An anchor can make a scalar secret at a different location from its definition.
            _ => None,
        }
    }

    fn mapping(&mut self, ctx: Context, depth: usize) -> Option<()> {
        let mut seen = BTreeSet::new();
        loop {
            let (event, key_span) = self.next()?;
            let name = match event {
                Event::MappingEnd { .. } => return Some(()),
                Event::Scalar {
                    value,
                    anchor_id: 0,
                    tag: None,
                    ..
                } if key_span.start.line() == key_span.end.line() => value,
                _ => return None,
            };
            if text::ambiguous(&name) || !seen.insert(name.clone()) {
                return None;
            }
            if !ctx.assignments
                && matches!(
                    name.as_ref(),
                    "content" | "configs" | "secrets" | "include" | "extends" | "<<"
                )
            {
                // Referenced or merged content cannot be described by this request alone.
                return None;
            }
            let (event, value_span) = self.next()?;
            let command = matches!(name.as_ref(), "command" | "entrypoint" | "test");
            let secret = ctx.assignments || (!command && key::secret(&name));
            let driver_options = name == "driver_opts";
            let child = Context {
                flow: ctx.flow,
                assignments: ctx.assignments || matches!(name.as_ref(), "environment" | "args"),
                secret_line: secret.then_some(key_span.start.line()),
                location: !driver_options && (ctx.location || (!ctx.assignments && key::decision(&name))),
                inspect: ctx.inspect || command || driver_options,
                driver_options: ctx.driver_options || driver_options,
            };
            if child.assignments
                && !secret
                && !matches!(
                    event,
                    Event::MappingStart {
                        style: StructureStyle::Block,
                        ..
                    } | Event::SequenceStart {
                        style: StructureStyle::Block,
                        ..
                    }
                )
            {
                // A variable list must be a mapping or sequence to distinguish values from names.
                return None;
            }
            self.node(event, value_span, child, depth)?;
        }
    }

    fn scalar(&mut self, value: &str, style: ScalarStyle, span: Span, ctx: Context) -> Option<()> {
        if !inline_scalar(style, span) {
            return None;
        }
        if text::has_controls(value) || ((ctx.location || ctx.inspect) && value.contains(HIDDEN)) {
            return None;
        }
        if (ctx.location || ctx.driver_options)
            && value.as_bytes().windows(2).any(|pair| {
                pair[0] == b'$' && (pair[1] == b'{' || pair[1] == b'_' || pair[1].is_ascii_alphabetic())
            })
        {
            // The actual access can depend on the server environment or a separate env file.
            return None;
        }
        let replacement = if let Some(line) = ctx.secret_line {
            if matches!(style, ScalarStyle::Plain { implicit: true, .. }) {
                // An omitted environment value imports by name and has no value in the request.
                return Some(());
            }
            if line != span.start.line() || value.contains(['\r', '\n']) {
                return None;
            }
            Some(HIDDEN.to_owned())
        } else if ctx.assignments {
            let (name, assigned) = value
                .split_once('=')
                .map_or((value, false), |(name, _)| (name, true));
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return None;
            }
            assigned.then(|| format!("{name}={HIDDEN}"))
        } else {
            let masked = text::mask(value);
            (masked != value).then(|| masked.into_owned())
        };
        if let Some(replacement) = replacement {
            if ctx.location || (ctx.flow && (ctx.assignments || ctx.secret_line.is_some())) {
                return None;
            }
            // JSON string escapes are a subset of YAML double-quoted scalar escapes.
            self.edit(span, serde_json::to_string(&replacement).ok()?)?;
        }
        Some(())
    }

    fn edit(&mut self, span: Span, replacement: String) -> Option<()> {
        self.edits
            .push((span.start.byte_offset()?..span.end.byte_offset()?, replacement));
        Some(())
    }

    fn finish(mut self, source: &str) -> Option<String> {
        self.edits.sort_unstable_by_key(|(span, _)| span.start);
        let mut output = String::with_capacity(source.len());
        let mut offset = 0;
        for (span, replacement) in self.edits {
            output.push_str(source.get(offset..span.start)?);
            output.push_str(&replacement);
            offset = span.end;
        }
        output.push_str(source.get(offset..)?);
        Some(output)
    }
}

fn inline_scalar(style: ScalarStyle, span: Span) -> bool {
    !matches!(style, ScalarStyle::Literal { .. } | ScalarStyle::Folded { .. })
        && span.start.line() == span.end.line()
}
