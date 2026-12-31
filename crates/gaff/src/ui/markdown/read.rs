use std::ops::Range;

use rune::{LineFill, LineLayout, Span};
use rune_kit::Kit;

use super::Block;
use super::draw::block_draw_code_language;

/// A block read as text instead of edited: the words as a reader meets them, the inline marks
/// taken out, and the spans that style what is left at their own offsets in that text. A block
/// nobody is editing draws this way, so a drag can select across blocks.
#[derive(Clone)]
pub struct BlockRead {
    pub shown: String,
    pub spans: Vec<Span>,
    pub strikes: Vec<Range<usize>>,
    // Each link's words in the read text, its whole range in the block's text, and its address.
    pub links: Vec<(Range<usize>, Range<usize>, String)>,
    // The raw byte ranges the read text leaves out, so a press can be put back on the block's
    // own text, and the inline mark delimiters with whether each opens or closes its mark.
    hidden: Vec<Range<usize>>,
    delimiters: Vec<(Range<usize>, bool)>,
    raw_len: usize,
    pub line_layouts: Vec<LineLayout>,
    pub line_fills: Vec<LineFill>,
}

// Walks the boundaries of `raw`, reporting each with the block's own byte, the read text's byte,
// and the hidden range that starts there. Hidden bytes never advance the read text.
fn walk<R>(
    hidden_ranges: &[Range<usize>],
    raw: &str,
    raw_len: usize,
    mut visit: impl FnMut(usize, usize, Option<&Range<usize>>) -> Option<R>,
) -> Option<R> {
    let (mut at, mut counted) = (0, 0);

    loop {
        let hidden = hidden_ranges
            .iter()
            .find(|range| range.start <= at && at < range.end);

        if let Some(value) = visit(at, counted, hidden) {
            return Some(value);
        }

        match hidden {
            Some(range) => at = range.end,
            None if at >= raw_len => return None,
            None => {
                let step = raw[at..].chars().next().map_or(1, char::len_utf8);

                counted += step;
                at += step;
            }
        }
    }
}

impl BlockRead {
    /// The block's own byte where a caret lands for the read text's byte `shown`: after any
    /// hidden mark that stands in front of the word there.
    pub fn raw_at(&self, raw: &str, shown: usize) -> usize {
        walk(&self.hidden, raw, self.raw_len, |at, counted, hidden| {
            (hidden.is_none() && counted >= shown).then_some(at)
        })
        .unwrap_or(self.raw_len)
    }

    // The read text's byte for a byte of the block's own text: hidden marks before it take no
    // room in the read text.
    fn shown_at(&self, raw: usize) -> usize {
        let raw = raw.min(self.raw_len);
        let mut hidden = 0;

        for range in &self.hidden {
            if range.end <= raw {
                hidden += range.end - range.start;
            } else if range.start < raw {
                hidden += raw - range.start;
            }
        }

        raw.saturating_sub(hidden)
    }

    /// Each inline mark delimiter with whether it opens or closes its mark, in raw bytes.
    pub fn delimiters(&self) -> &[(Range<usize>, bool)] {
        &self.delimiters
    }

    /// Whether the raw range touches bytes the read text leaves out.
    pub fn contains_hidden(&self, raw: Range<usize>) -> bool {
        self.hidden
            .iter()
            .any(|hidden| hidden.start < raw.end && hidden.end > raw.start)
    }

    /// The range in the read text that a range of the block's own bytes covers.
    pub fn shown_range(&self, raw: Range<usize>) -> Range<usize> {
        let from = self.shown_at(raw.start);

        from..self.shown_at(raw.end).max(from)
    }

    /// The block's own byte where a run ending at the read text's byte `shown` stops: before any
    /// hidden mark that follows the word there.
    pub fn raw_end(&self, raw: &str, shown: usize) -> usize {
        walk(&self.hidden, raw, self.raw_len, |at, counted, _| {
            (counted >= shown).then_some(at)
        })
        .unwrap_or(self.raw_len)
    }

    fn shown_pos(&self, raw: &str, source: usize) -> Option<usize> {
        let target = source.min(self.raw_len);

        walk(&self.hidden, raw, self.raw_len, |at, counted, _| {
            if at == target {
                Some(Some(counted))
            } else if at > target {
                Some(None)
            } else {
                None
            }
        })
        .flatten()
    }
}

/// Draws one block as text a person can read and select, with its inline marks taken out.
pub fn block_read(kind: Block, text: &str, k: &Kit) -> BlockRead {
    block_read_code_language(kind, text, k, None)
}

/// Draws one block as read text, with its code language when it has one.
pub fn block_read_code_language(
    kind: Block,
    text: &str,
    k: &Kit,
    code_language: Option<&str>,
) -> BlockRead {
    let drawn = block_draw_code_language(kind, text, k, code_language);

    if drawn.hidden.is_empty() {
        return BlockRead {
            shown: text.to_string(),
            spans: drawn.spans,
            strikes: drawn.strikes,
            links: drawn.links,
            hidden: Vec::new(),
            delimiters: Vec::new(),
            raw_len: text.len(),
            line_layouts: drawn.line_layouts,
            line_fills: drawn.line_fills,
        };
    }

    let hidden = drawn.hidden;
    let mut shown = String::with_capacity(text.len());

    walk(&hidden, text, text.len(), |at, _, gap| {
        if gap.is_none() && at < text.len() {
            let next = text[at..].chars().next().unwrap_or(' ');

            shown.push(next);
        }

        None::<()>
    });

    let read = BlockRead {
        shown,
        spans: Vec::new(),
        strikes: Vec::new(),
        links: Vec::new(),
        hidden,
        delimiters: drawn.delimiters,
        raw_len: text.len(),
        line_layouts: drawn.line_layouts,
        line_fills: Vec::new(),
    };
    let map = |source: usize| read.shown_pos(text, source);

    let styled = drawn
        .spans
        .iter()
        .filter_map(|span| {
            let start = map(span.start as usize)?;
            let end = map(span.end as usize)?;

            (start < end).then(|| {
                let mut copy = span.clone();
                copy.start = start as u32;
                copy.end = end as u32;
                copy
            })
        })
        .collect();

    let strikes = drawn
        .strikes
        .iter()
        .filter_map(|range| Some(map(range.start)?..map(range.end)?))
        .collect();

    let links = drawn
        .links
        .iter()
        .filter_map(|(label, whole, url)| {
            let start = map(label.start)?;
            let end = map(label.end)?;

            (start < end).then(|| (start..end, whole.clone(), url.clone()))
        })
        .collect();

    let line_fills = drawn
        .line_fills
        .iter()
        .filter_map(|fill| {
            let range = read.shown_range(fill.range());

            (!range.is_empty()).then_some(LineFill {
                start: range.start as u32,
                end: range.end as u32,
                ..*fill
            })
        })
        .collect();

    BlockRead {
        spans: styled,
        strikes,
        links,
        line_fills,
        ..read
    }
}
