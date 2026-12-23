//! Masks Compose values at their source spans, keeping the lines that describe runtime risk.

use std::ops::Range;

use serde_saphyr::granit_parser::{Event, Parser, ScalarStyle, Span, StrInput, StructureStyle};

use super::{HIDDEN, key, url};

pub(super) fn preview(source: &str) -> Option<String> {
    if source.lines().any(|line| line.starts_with('%')) {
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
            } if ctx.secret_line.is_some() && !ctx.flow => self.mask_block_items(depth + 1),
            Event::SequenceStart {
                style: StructureStyle::Flow,
                anchor_id: 0,
                tag: None,
                ..
            } if ctx.secret_line.is_some() => {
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

    fn mask_block_items(&mut self, depth: usize) -> Option<()> {
        loop {
            let (event, span) = self.next()?;
            if matches!(event, Event::SequenceEnd { .. }) {
                return Some(());
            }
            let hidden = serde_json::to_string(HIDDEN).ok()?;
            if matches!(
                event,
                Event::Scalar {
                    style: ScalarStyle::Plain { implicit: true, .. },
                    anchor_id: 0,
                    tag: None,
                    ..
                }
            ) {
                // For an omitted item, the span covers the dash rather than a value.
                self.edit(Span::empty(span.end), format!(" {hidden}"))?;
            } else {
                let span = self.inline_span(event, span, depth)?;
                self.edit(span, hidden)?;
            }
        }
    }

    fn inline_span(&mut self, event: Event<'a>, span: Span, depth: usize) -> Option<Span> {
        match event {
            Event::Scalar {
                style,
                anchor_id: 0,
                tag: None,
                ..
            } if inline_scalar(style, span) => Some(span),
            Event::SequenceStart {
                style: StructureStyle::Flow,
                anchor_id: 0,
                tag: None,
                ..
            }
            | Event::MappingStart {
                style: StructureStyle::Flow,
                anchor_id: 0,
                tag: None,
                ..
            } => self.inline_collection(span, depth + 1),
            _ => None,
        }
    }

    fn inline_collection(&mut self, start: Span, depth: usize) -> Option<Span> {
        if depth > 32 {
            return None;
        }
        loop {
            let (event, span) = self.next()?;
            if start.start.line() != span.end.line() {
                return None;
            }
            if matches!(event, Event::SequenceEnd { .. } | Event::MappingEnd { .. }) {
                return Some(Span::new(start.start, span.end));
            }
            // Consume and validate each item before replacing the whole span.
            self.inline_span(event, span, depth)?;
        }
    }

    fn mapping(&mut self, ctx: Context, depth: usize) -> Option<()> {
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
            if name == "content" {
                // Compose configs and secrets can embed a whole file here.
                return None;
            }
            let (event, value_span) = self.next()?;
            let secret =
                ctx.assignments || key::secret(&name) || matches!(name.as_ref(), "entrypoint" | "test");
            let child = Context {
                flow: ctx.flow,
                assignments: matches!(name.as_ref(), "environment" | "args"),
                secret_line: secret.then_some(key_span.start.line()),
            };
            if child.assignments && matches!(&event, Event::Scalar { value, .. } if !value.is_empty()) {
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
        let replacement = if let Some(line) = ctx.secret_line {
            if matches!(style, ScalarStyle::Plain { implicit: true, .. }) {
                // An omitted environment value imports by name and has no value in the request.
                return Some(());
            }
            if line != span.start.line() {
                return None;
            }
            Some(HIDDEN.to_owned())
        } else {
            scalar_preview(value, ctx.assignments)
        };
        if let Some(replacement) = replacement {
            if ctx.flow {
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

fn scalar_preview(value: &str, assignments: bool) -> Option<String> {
    if let Some((name, rhs)) = value.split_once('=')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        && !name.is_empty()
    {
        let preview = if assignments || key::secret(name) {
            Some(HIDDEN.to_owned())
        } else {
            url::preview(rhs, false)
        };
        return preview.map(|text| format!("{name}={text}"));
    }
    if assignments && !value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Some(HIDDEN.to_owned());
    }
    url::preview(value, false)
}
