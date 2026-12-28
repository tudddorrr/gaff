use std::ops::Range;

use rune::{LineFill, LineLayout, Span};
use rune_kit::Kit;

use super::Block;
use super::inline::inline;
use super::parse::{heading_size, quote_mark};
use crate::theme::space;

/// Everything the pane draws over one block's text.
#[derive(Default)]
pub struct BlockDraw {
    pub spans: Vec<Span>,
    pub strikes: Vec<Range<usize>>,
    // Each link's words and whole range in the block's own text, and the address it opens.
    pub links: Vec<(Range<usize>, Range<usize>, String)>,
    pub hidden: Vec<Range<usize>>,
    // Each inline mark's opening and closing delimiter ranges, in the block's own bytes.
    pub delimiters: Vec<(Range<usize>, bool)>,
    // What a range draws instead of its own bytes: the space an empty heading holds, drawn as a
    // zero-width space so it measures at the heading's size and shows nothing.
    pub shown: Vec<(Range<usize>, String)>,
    // Quote lines draw nested steps and bars from these, indexed by source line.
    pub line_layouts: Vec<LineLayout>,
    pub line_fills: Vec<LineFill>,
}

impl BlockDraw {
    pub(super) fn hide(&mut self, at: usize, to: usize) {
        if at < to {
            self.hidden.push(at..to);
        }
    }

    pub(super) fn mark(&mut self, open: Range<usize>, close: Range<usize>) {
        self.hide(open.start, open.end);
        self.hide(close.start, close.end);
        self.delimiters.push((open, true));
        self.delimiters.push((close, false));
    }
}

/// Draws one block's text as the block it is.
pub fn block_draw(kind: Block, text: &str, k: &Kit) -> BlockDraw {
    block_draw_code_language(kind, text, k, None)
}

/// Draws one block's text with the code language of a code block, when it has one.
pub fn block_draw_code_language(
    kind: Block,
    text: &str,
    k: &Kit,
    code_language: Option<&str>,
) -> BlockDraw {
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
        Block::Code => {
            out.spans.push(Span::new(0, text.len()).mono());

            if let Some(code_language) = code_language {
                let theme = rune_kit::syntax::SyntaxTheme::from_kit(k);
                let ranges =
                    rune_kit::syntax::Highlighter::builtin().highlight(Some(code_language), text);

                out.spans.extend(theme.spans(&ranges, 0));
            }
        }
        Block::Table => {
            out.spans.push(Span::new(0, text.len()).mono());
        }
        Block::Quote => {
            let mut at = 0;

            for line in text.split('\n') {
                let mut mark = 0;

                while let Some(len) = quote_mark(&line[mark..]) {
                    mark += len;
                }

                if mark > 0 {
                    out.hide(at, at + mark);
                    // LineFill draws every bar at the field edge, so a run of `>` marks steps in once.
                    let inset = space::LG;

                    out.line_layouts.push(LineLayout {
                        first_line_x: inset,
                        wrap_x: inset,
                        nowrap: false,
                    });

                    if mark < line.len() {
                        out.line_fills.push(
                            LineFill::new(at, at + line.len()).left_bar(space::XXS, k.c.text_faint),
                        );
                    }
                } else {
                    out.line_layouts.push(LineLayout::default());
                }

                inline(&line[mark..], at + mark, k, &mut out);
                at += line.len() + 1;
            }

            while out
                .line_layouts
                .last()
                .is_some_and(|layout| layout.is_default())
            {
                out.line_layouts.pop();
            }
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
