use std::ops::Range;

use rune::Span;
use rune_kit::Kit;

use super::Block;
use super::draw::block_draw;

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
    // The raw byte ranges the read text leaves out, in order, so a press can be put back on the
    // block's own text.
    hidden: Vec<Range<usize>>,
    raw_len: usize,
}

impl BlockRead {
    // The block's own byte for the read text's byte `shown`, in front of any hidden mark.
    fn seek(&self, raw: &str, shown: usize) -> usize {
        let (mut at, mut counted) = (0, 0);

        while at < self.raw_len {
            match self
                .hidden
                .iter()
                .find(|range| range.start <= at && at < range.end)
            {
                Some(range) => {
                    at = range.end;
                }
                None if counted >= shown => break,
                None => {
                    let next = raw[at..].chars().next().unwrap_or(' ');
                    let step = next.len_utf8();

                    counted += step;
                    at += step;
                }
            }
        }

        at
    }

    /// The block's own byte where a caret lands for the read text's byte `shown`: after any
    /// hidden mark that stands in front of the word there.
    pub fn raw_at(&self, raw: &str, shown: usize) -> usize {
        self.seek(raw, shown)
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

    /// The range in the read text that a range of the block's own bytes covers.
    pub fn shown_range(&self, raw: std::ops::Range<usize>) -> std::ops::Range<usize> {
        let from = self.shown_at(raw.start);

        from..self.shown_at(raw.end).max(from)
    }

    /// The block's own byte where a run ending at the read text's byte `shown` stops: before any
    /// hidden mark that follows the word there.
    pub fn raw_end(&self, raw: &str, shown: usize) -> usize {
        let mut at = 0;
        let mut counted = 0;

        while at < self.raw_len && counted < shown {
            match self
                .hidden
                .iter()
                .find(|range| range.start <= at && at < range.end)
            {
                Some(range) => at = range.end,
                None => {
                    let next = raw[at..].chars().next().unwrap_or(' ');
                    let step = next.len_utf8();

                    counted += step;
                    at += step;
                }
            }
        }

        at
    }
}

/// Draws one block as text a person can read and select, with its inline marks taken out.
pub fn block_read(kind: Block, text: &str, k: &Kit) -> BlockRead {
    let drawn = block_draw(kind, text, k);

    if drawn.hidden.is_empty() {
        return BlockRead {
            shown: text.to_string(),
            spans: drawn.spans,
            strikes: drawn.strikes,
            links: drawn.links,
            hidden: Vec::new(),
            raw_len: text.len(),
        };
    }

    let mut shown = String::with_capacity(text.len());
    let mut at = 0;

    while at < text.len() {
        let hidden = drawn
            .hidden
            .iter()
            .find(|range| range.start <= at && at < range.end);

        match hidden {
            Some(range) => {
                at = range.end;
            }
            None => {
                let next = text[at..].chars().next().unwrap_or(' ');
                let step = next.len_utf8();

                shown.push(next);
                at += step;
            }
        }
    }

    let map = |source: usize| -> Option<usize> {
        let (mut at, mut counted) = (0, 0);

        while at < source.min(text.len()) {
            let hidden = drawn
                .hidden
                .iter()
                .find(|range| range.start <= at && at < range.end);

            match hidden {
                Some(range) => {
                    at = range.end;
                }
                None => {
                    let next = text[at..].chars().next().unwrap_or(' ');
                    let step = next.len_utf8();

                    counted += step;
                    at += step;
                }
            }
        }

        (at == source.min(text.len())).then_some(counted)
    };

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

    BlockRead {
        shown,
        spans: styled,
        strikes,
        links,
        hidden: drawn.hidden,
        raw_len: text.len(),
    }
}
