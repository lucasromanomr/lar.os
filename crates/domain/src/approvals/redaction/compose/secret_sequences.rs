//! Finds safe replacement spans for sequences under secret fields.

use serde_saphyr::granit_parser::{Event, ScalarStyle, Span, StructureStyle};

use super::{ComposePreview, HIDDEN, inline_scalar};

impl<'a> ComposePreview<'a> {
    /// Masks individual items of a secret block sequence.
    pub(super) fn mask_block_items(&mut self, depth: usize) -> Option<()> {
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

    /// Finds a safe single-line span for a complete flow collection.
    pub(super) fn inline_collection(&mut self, start: Span, depth: usize) -> Option<Span> {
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
}
