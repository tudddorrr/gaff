use std::ops::Range;

use rune::Span;
use rune_kit::Kit;

use super::Block;
use super::inline::inline;
use super::parse::heading_size;

/// Everything the pane draws over one block's text.
#[derive(Default)]
pub struct BlockDraw {
    pub spans: Vec<Span>,
    pub strikes: Vec<Range<usize>>,
    // Each link's words and whole range in the block's own text, and the address it opens.
    pub links: Vec<(Range<usize>, Range<usize>, String)>,
    pub hidden: Vec<Range<usize>>,
    // What a range draws instead of its own bytes: the space an empty heading holds, drawn as a
    // zero-width space so it measures at the heading's size and shows nothing.
    pub shown: Vec<(Range<usize>, String)>,
}

impl BlockDraw {
    pub(super) fn hide(&mut self, at: usize, to: usize) {
        if at < to {
            self.hidden.push(at..to);
        }
    }
}

/// Draws one block's text as the block it is.
pub fn block_draw(kind: Block, text: &str, k: &Kit) -> BlockDraw {
    let mut out = BlockDraw::default();

    match kind {
        Block::Heading(level) => {
            let size = heading_size(level);

            if text.trim().is_empty() {
                // The block holds one space while it has no words. Drawn as a zero-width space
                // at the heading's size, it gives the line a glyph to measure and shows nothing.
                out.spans.push(Span::new(0, 1).weight(600.0).size(size));
                out.shown.push((0..1, "\u{200b}".to_string()));
            } else {
                out.spans
                    .push(Span::new(0, text.len()).weight(600.0).size(size));
                inline(text, 0, k, &mut out);
            }
        }
        Block::Code | Block::Table => {
            out.spans.push(Span::new(0, text.len()).mono());
        }
        _ => {
            if matches!(kind, Block::Task(true)) && !text.is_empty() {
                out.spans
                    .push(Span::new(0, text.len()).color(k.c.text_muted));
            }

            let mut at = 0;

            for line in text.split('\n') {
                inline(line, at, k, &mut out);
                at += line.len() + 1;
            }
        }
    }

    out
}
