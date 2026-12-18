//! What the pane draws over one block's own text: the marks that give it its shape, and the
//! markers it keeps out of the way. A block is stored as blocks, so its kind comes from the block
//! itself, not from a mark a line happens to carry.

use std::ops::Range;

use rune::Span;
use rune_kit::Kit;

use crate::theme::{font, space};

/// The kind of one block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Block {
    #[default]
    Text,
    Heading(usize),
    Bullet,
    Numbered,
    Quote,
    Code,
    Table,
    Image,
    Video,
}

/// The kinds the menus offer, in order. Headings stop at four, as Notion's do: a deeper heading
/// reads smaller than the words around it and is no block a person picks.
pub const BLOCKS: [Block; 9] = [
    Block::Text,
    Block::Heading(1),
    Block::Heading(2),
    Block::Heading(3),
    Block::Heading(4),
    Block::Bullet,
    Block::Numbered,
    Block::Quote,
    Block::Code,
];

impl Block {
    /// The kind's name in the room, which both sides read.
    pub fn name(self) -> &'static str {
        match self {
            Block::Text => "text",
            Block::Heading(1) => "heading1",
            Block::Heading(2) => "heading2",
            Block::Heading(3) => "heading3",
            Block::Heading(4) => "heading4",
            Block::Heading(5) => "heading5",
            Block::Heading(_) => "heading6",
            Block::Bullet => "bullet",
            Block::Numbered => "numbered",
            Block::Quote => "quote",
            Block::Code => "code",
            Block::Table => "table",
            Block::Image => "image",
            Block::Video => "video",
        }
    }

    /// The kind a room name stands for, or none for a kind this build does not draw.
    pub fn from_name(name: &str) -> Option<Block> {
        Some(match name {
            "text" => Block::Text,
            "heading1" => Block::Heading(1),
            "heading2" => Block::Heading(2),
            "heading3" => Block::Heading(3),
            "heading4" => Block::Heading(4),
            "heading5" => Block::Heading(5),
            "heading6" => Block::Heading(6),
            "bullet" => Block::Bullet,
            "numbered" => Block::Numbered,
            "quote" => Block::Quote,
            "code" => Block::Code,
            "table" => Block::Table,
            "image" => Block::Image,
            "video" => Block::Video,
            _ => return None,
        })
    }

    /// The markdown a line of this block opens with, for the text a model reads.
    pub fn marker(self) -> String {
        match self {
            Block::Text | Block::Table | Block::Image | Block::Video => String::new(),
            Block::Heading(level) => format!("{} ", "#".repeat(level.clamp(1, 6))),
            Block::Bullet => "- ".to_string(),
            Block::Numbered => "1. ".to_string(),
            Block::Quote => "> ".to_string(),
            Block::Code => "```".to_string(),
        }
    }

    /// The block a line of plain markdown belongs to, used when a document written as text is
    /// read and when a mark is typed on a block with no words.
    pub fn of_line(line: &str) -> Block {
        if let Some((hashes, _, _)) = heading(line) {
            return Block::Heading(hashes);
        }

        if quote_mark(line).is_some() {
            return Block::Quote;
        }

        if line.starts_with('|') {
            return Block::Table;
        }

        match list_mark(line) {
            Some(len) if line[..len].starts_with(|c: char| c.is_ascii_digit()) => Block::Numbered,
            Some(_) => Block::Bullet,
            None if is_fence(line) => Block::Code,
            None => Block::Text,
        }
    }

    /// The kind's name in an element key: `heading-2`, `bullet`, and so on.
    pub fn key(self) -> String {
        match self {
            Block::Text => "text".to_string(),
            Block::Heading(level) => format!("heading-{level}"),
            Block::Bullet => "bullet".to_string(),
            Block::Numbered => "numbered".to_string(),
            Block::Quote => "quote".to_string(),
            Block::Code => "code".to_string(),
            Block::Table => "table".to_string(),
            Block::Image => "image".to_string(),
            Block::Video => "video".to_string(),
        }
    }
}

// The selection without air at either end: a mark wraps words, and a mark whose opening sits
// beside a space is no emphasis a reader or a parser takes.
fn trimmed(body: &str, a: usize, b: usize) -> (usize, usize) {
    let (mut a, mut b) = (a.min(b).min(body.len()), a.max(b).min(body.len()));

    while a < b && body[a..].chars().next().is_some_and(|c| c.is_whitespace()) {
        a += body[a..].chars().next().map_or(1, char::len_utf8);
    }

    while b > a
        && body[..b]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_whitespace())
    {
        b -= body[..b].chars().next_back().map_or(1, char::len_utf8);
    }

    (a, b)
}

// Where the mark `open`/`close` covers the bytes `a..b`: the opening marker's start, the marker
// length to take off, the closing marker's start and its length. A mark added to words that
// already wear another mark nests, and a selection may cover only part of marked words, so the
// pair is found by the markdown runs that enclose the selection.
pub fn mark_span(
    body: &str,
    a: usize,
    b: usize,
    open: &str,
    close: &str,
) -> Option<(usize, usize, usize, usize)> {
    let len = body.len();

    if a >= b || b > len {
        return None;
    }

    if open != close {
        let (mut at, mut depth, mut start) = (0, 0usize, 0usize);

        while at < len {
            if depth > 0 && body[at..].starts_with(close) {
                depth -= 1;

                if depth == 0 && start <= a && b <= at {
                    return Some((start - open.len(), open.len(), at, close.len()));
                }

                at += close.len();

                continue;
            }

            if body[at..].starts_with(open) {
                if depth == 0 {
                    start = at + open.len();
                }

                depth += 1;
                at += open.len();

                continue;
            }

            at += body[at..].chars().next().map_or(1, char::len_utf8);
        }

        return None;
    }

    let ch = open.chars().next()?;
    let need_mark = open.chars().count();
    let mut frames: Vec<(usize, usize, usize)> = Vec::new();
    let mut pos = 0;

    while pos < len {
        if ch != '`'
            && body[pos..].starts_with('`')
            && let Some(next) = body[pos + 1..].find('`')
        {
            pos += next + 2;

            continue;
        }

        if ch != '`'
            && body[pos..].starts_with("](")
            && let Some(next) = body[pos + 2..].find(')')
        {
            pos += next + 3;

            continue;
        }

        let rest = &body[pos..];
        let Some(c) = rest.chars().next() else {
            break;
        };

        if c != ch {
            pos += c.len_utf8();

            continue;
        }

        let run = rest.chars().take_while(|c| *c == ch).count();
        let after = rest[run * ch.len_utf8()..].chars().next();
        let before = body[..pos].chars().next_back();
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let words = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
        let can_open = !space(after) && !(ch == '_' && words(before));
        let can_close = !space(before) && !(ch == '_' && words(after));

        if ch == '`' {
            // Code spans pair their backticks in order.
            if let Some((start, need, content)) = frames.pop() {
                let _ = (start, need);

                if content <= a && b <= pos {
                    return Some((start, 1, pos, 1));
                }
            } else {
                frames.push((pos, 1, pos + 1));
            }

            pos += run;

            continue;
        }

        let mut left = run;
        let mut consumed = 0;

        while can_close && left > 0 && !frames.is_empty() {
            let (open_start, need, content_start) = *frames.last().unwrap_or(&(0, 0, 0));

            if left < need {
                break;
            }

            frames.pop();

            let segment_start = pos + consumed;
            let styled = match need_mark {
                1 => need == 1 || need >= 3,
                2 => need >= 2,
                _ => need >= need_mark,
            };

            if styled && content_start <= a && b <= segment_start {
                let close_remove = segment_start + need - need_mark;

                return Some((open_start, need_mark, close_remove, need_mark));
            }

            consumed += need * ch.len_utf8();
            left -= need;
        }

        if left > 0 && can_open {
            let open_start = pos + consumed;
            let content_start = open_start + left * ch.len_utf8();

            frames.push((open_start, left, content_start));
        }

        pos += run * ch.len_utf8();
    }

    None
}

/// Whether the selection already carries the mark, which the menu draws as pressed.
pub fn carries_mark(body: &str, a: usize, b: usize, open: &str, close: &str) -> bool {
    mark_span(body, a, b, open, close).is_some()
}

/// Wraps the selection in a mark, or takes the mark off when it already closes around it.
pub fn toggle_mark(
    body: &str,
    a: usize,
    b: usize,
    open: &str,
    close: &str,
) -> (String, usize, usize) {
    let (a, b) = trimmed(body, a, b);

    if a == b {
        return (body.to_string(), a, b);
    }

    if let Some((open_at, open_len, close_at, close_len)) = mark_span(body, a, b, open, close) {
        let mut next = String::with_capacity(body.len().saturating_sub(open_len + close_len));

        next.push_str(&body[..open_at]);
        next.push_str(&body[open_at + open_len..a]);
        next.push_str(&body[a..b]);
        next.push_str(&body[b..close_at]);
        next.push_str(&body[close_at + close_len..]);

        return (next, a - open_len, b - open_len);
    }

    let mut next = String::with_capacity(body.len() + open.len() + close.len());

    next.push_str(&body[..a]);
    next.push_str(open);
    next.push_str(&body[a..b]);
    next.push_str(close);
    next.push_str(&body[b..]);

    (next, a + open.len(), b + open.len())
}

// The mark tokens gone from a stretch of text, links kept as their words. It is what Clear
// formatting leaves behind inside a selection.
// The mark tokens gone from a stretch of text, leaving every character that is not a mark. Links
// keep their labels and code spans keep their words.
fn without_inline_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;

    while at < text.len() {
        let rest = &text[at..];

        if rest.starts_with('`')
            && let Some(len) = rest[1..].find('`')
        {
            out.push_str(&rest[1..1 + len]);
            at += len + 2;

            continue;
        }

        if rest.starts_with('[')
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close + 2..].find(')')
        {
            out.push_str(&without_inline_marks(&rest[1..close]));
            at += close + end + 3;

            continue;
        }

        if rest.starts_with("<u>")
            && let Some(len) = rest[3..].find("</u>")
        {
            out.push_str(&without_inline_marks(&rest[3..3 + len]));
            at += len + 7;

            continue;
        }

        if rest.starts_with("~~")
            && let Some(len) = rest[2..].find("~~")
        {
            out.push_str(&without_inline_marks(&rest[2..2 + len]));
            at += len + 4;

            continue;
        }

        let first = rest.chars().next().unwrap_or(' ');

        if (first == '*' || first == '_')
            && let Some(close) = star_close(text, at, first)
        {
            let run = rest.chars().take_while(|c| *c == first).count();

            out.push_str(&without_inline_marks(&text[at + run..close]));
            at = close + run;

            continue;
        }

        out.push(first);
        at += first.len_utf8();
    }

    out
}

/// Takes every mark off the selection: the marks that close around it come off whole, and the
/// marks inside it lose their tokens. Links stay as their words.
pub fn clear_marks(body: &str, a: usize, b: usize) -> (String, usize, usize) {
    let (mut a, mut b) = trimmed(body, a, b);

    if a == b {
        return (body.to_string(), a, b);
    }

    let mut text = body.to_string();

    loop {
        let mut took = false;

        for (open, close) in [
            ("**", "**"),
            ("~~", "~~"),
            ("<u>", "</u>"),
            ("_", "_"),
            ("*", "*"),
            ("`", "`"),
        ] {
            if carries_mark(&text, a, b, open, close) {
                let (next, from, to) = toggle_mark(&text, a, b, open, close);

                text = next;
                a = from;
                b = to;
                took = true;

                break;
            }
        }

        if !took {
            break;
        }
    }

    let inside = &text[a..b];
    let cleaned = without_inline_marks(inside);

    if cleaned != inside {
        let mut next = String::with_capacity(text.len() - inside.len() + cleaned.len());

        next.push_str(&text[..a]);
        next.push_str(&cleaned);
        next.push_str(&text[b..]);

        let len = cleaned.len();

        text = next;
        b = a + len;
    }

    (text, a, b)
}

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
    fn hide(&mut self, at: usize, to: usize) {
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
        Block::Code => {
            out.spans.push(Span::new(0, text.len()).mono());
        }
        Block::Table => {
            out.spans.push(Span::new(0, text.len()).mono());
        }
        _ => {
            let mut at = 0;

            for line in text.split('\n') {
                inline(line, at, k, &mut out);
                at += line.len() + 1;
            }
        }
    }

    out
}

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

/// The kind change a mark typed at the head of a block's text asks for, and the text that is left
/// after the mark. A block that already is that kind answers none.
pub fn remark_block(kind: Block, text: &str) -> Option<(Block, String, usize)> {
    match kind {
        Block::Code | Block::Table | Block::Image | Block::Video => return None,
        _ => {}
    }

    let mark = mark_len(text);

    if mark == 0 {
        return None;
    }

    let next = Block::of_line(text);

    if next == kind {
        return None;
    }

    Some((next, text[mark..].to_string(), mark))
}

/// How much of a line its block mark takes, so a typed mark can be told from words.
pub fn mark_len(line: &str) -> usize {
    if let Some((hashes, _, _)) = heading(line) {
        return hashes + 1;
    }

    if let Some(len) = list_mark(line) {
        return len;
    }

    quote_mark(line).unwrap_or(0)
}

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

// The `>` a quote opens with, and the space after it.
fn quote_mark(line: &str) -> Option<usize> {
    let rest = line.strip_prefix('>')?;

    Some(line.len() - rest.len() + usize::from(rest.starts_with(' ')))
}

// A list item's mark and the space after it, or none.
fn list_mark(line: &str) -> Option<usize> {
    if let Some(rest) = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))
    {
        return Some(line.len() - rest.len());
    }

    let digits = line.chars().take_while(char::is_ascii_digit).count();

    if digits > 0 && line[digits..].starts_with(". ") {
        return Some(digits + 2);
    }

    None
}

pub fn heading_size(level: usize) -> f32 {
    match level {
        1 => font::XXXL,
        2 => font::XXL,
        3 => font::XL,
        4 => font::LG,
        5 => font::MD,
        _ => font::SM,
    }
}

// A heading's run of hashes, the size it draws at, and the words after them. Six levels step
// down from the largest.
fn heading(line: &str) -> Option<(usize, f32, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();

    if hashes == 0 || hashes > 6 || !line[hashes..].starts_with(' ') {
        return None;
    }

    Some((hashes, heading_size(hashes), &line[hashes + 1..]))
}

// Inline marks, one pass over the line: code, bold, italic, and a link's target.

fn inline(line: &str, from: usize, k: &Kit, out: &mut BlockDraw) {
    let bytes = line.as_bytes();
    let mut at = 0;

    while at < bytes.len() {
        let rest = &line[at..];
        let start = from + at;

        if rest.starts_with('`')
            && let Some(len) = rest[1..].find('`')
        {
            out.spans.push(
                Span::new(start + 1, start + 1 + len)
                    .mono()
                    .bg(k.c.layer_02, space::XXS)
                    .color(k.c.text_base),
            );
            out.hide(start, start + 1);
            out.hide(start + len + 1, start + len + 2);
            at += len + 2;

            continue;
        }

        let first = rest.chars().next().unwrap_or(' ');

        if (first == '*' || first == '_')
            && let Some(close) = star_close(line, at, first)
        {
            let run = rest.chars().take_while(|c| *c == first).count();
            let close_len = run;
            let open_end = at + run;
            let span = Span::new(from + open_end, from + close);

            let styled = match run {
                1 => span.italic(),
                2 => span.bold(),
                _ => span.bold().italic(),
            };

            out.spans.push(styled);
            out.hide(from + at, from + open_end);
            out.hide(from + close, from + close + close_len);
            inline(&line[open_end..close], from + open_end, k, out);
            at = close + close_len;

            continue;
        }

        if rest.starts_with("~~")
            && let Some(len) = rest[2..].find("~~")
        {
            out.strikes.push(start + 2..start + 2 + len);
            out.hide(start, start + 2);
            out.hide(start + len + 2, start + len + 4);
            inline(&rest[2..2 + len], start + 2, k, out);
            at += len + 4;

            continue;
        }

        if rest.starts_with("<u>")
            && let Some(len) = rest[3..].find("</u>")
        {
            out.spans
                .push(Span::new(start + 3, start + 3 + len).underline(k.c.text_base));
            out.hide(start, start + 3);
            out.hide(start + len + 3, start + len + 7);
            inline(&rest[3..3 + len], start + 3, k, out);
            at += len + 7;

            continue;
        }

        if rest.starts_with('[')
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close + 2..].find(')')
        {
            out.spans
                .push(Span::new(start + 1, start + close).color(k.c.text_accent));
            out.links.push((
                start + 1..start + close,
                start..start + close + end + 3,
                rest[close + 2..close + 2 + end].to_string(),
            ));
            out.hide(start, start + 1);
            out.hide(start + close, start + close + end + 3);
            inline(&rest[1..close], start + 1, k, out);
            at += close + end + 3;

            continue;
        }

        at += rest.chars().next().map_or(1, char::len_utf8);
    }
}

// The byte offset of the closing run that matches the emphasis run at `open_at` in `line`, or
// none. Runs of `*` or `_` stack as marks nested inside marks, so `***word***` is one bold italic
// word, and `**hello *world***` closes the inner italic with the first star of the last run and
// the outer bold with the last two. Code spans and link addresses carry no emphasis runs.
fn star_close(line: &str, open_at: usize, ch: char) -> Option<usize> {
    let open_run = line[open_at..].chars().take_while(|c| *c == ch).count();
    let mut stack = vec![open_run];
    let bytes = line.len();
    let mut pos = open_at + open_run * ch.len_utf8();

    while pos < bytes {
        let rest = &line[pos..];

        if rest.starts_with('`')
            && let Some(next) = rest[1..].find('`')
        {
            pos += next + 2;

            continue;
        }

        if rest.starts_with("](")
            && let Some(next) = rest[2..].find(')')
        {
            pos += next + 3;

            continue;
        }

        let Some(c) = rest.chars().next() else {
            break;
        };

        if c != ch {
            pos += c.len_utf8();

            continue;
        }

        let run = rest.chars().take_while(|c| *c == ch).count();
        let after = rest[run * ch.len_utf8()..].chars().next();
        let before = line[..pos].chars().next_back();
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let words = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
        let can_open = !space(after) && !(ch == '_' && words(before));
        let can_close = !space(before) && !(ch == '_' && words(after));
        let mut left = run;
        let mut taken = 0;

        while can_close && left > 0 && !stack.is_empty() {
            let need = *stack.last().unwrap_or(&0);

            if left < need {
                break;
            }

            left -= need;
            stack.pop();

            if stack.is_empty() {
                return Some(pos + taken);
            }

            taken += need * ch.len_utf8();
        }

        if left > 0 && can_open {
            stack.push(left);
        }

        pos += run * ch.len_utf8();
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k() -> Kit {
        Kit::neutral(true)
    }

    fn covers(drawn: &BlockDraw, text: &str, word: &str) -> bool {
        let at = text.find(word).expect("the word is in the text") as u32;

        drawn
            .spans
            .iter()
            .any(|span| span.start == at && span.end == at + word.len() as u32)
    }

    // A heading steps down under the document's own title, so the two never read alike.
    #[test]
    fn a_heading_steps_down_under_the_title() {
        let title = font::XXXXL;
        let mut last = title;

        for level in 1..=6 {
            let size = heading_size(level);

            assert!(
                size < last,
                "heading {level} draws at {size}, no smaller than the step above"
            );
            last = size;
        }
    }

    // The menus stop at four headings: one deeper reads smaller than the body and is no block a
    // person picks.
    #[test]
    fn the_menus_offer_four_headings() {
        let deepest = BLOCKS
            .into_iter()
            .filter_map(|block| match block {
                Block::Heading(level) => Some(level),
                _ => None,
            })
            .max();

        assert_eq!(deepest, Some(4));
    }

    #[test]
    fn a_kind_name_round_trips() {
        for block in [
            Block::Text,
            Block::Heading(2),
            Block::Bullet,
            Block::Numbered,
            Block::Quote,
            Block::Code,
            Block::Table,
            Block::Image,
            Block::Video,
        ] {
            assert_eq!(Block::from_name(block.name()), Some(block));
        }

        assert_eq!(Block::from_name("columns"), None);
    }

    // A mark typed on a block with no kind of its own, or a new mark on an empty block, turns it
    // into that block. A mark the block already is leaves it alone.
    #[test]
    fn a_typed_mark_turns_the_block() {
        assert_eq!(
            remark_block(Block::Text, "# "),
            Some((Block::Heading(1), String::new(), 2))
        );
        assert_eq!(
            remark_block(Block::Heading(1), "## "),
            Some((Block::Heading(2), String::new(), 3))
        );
        assert_eq!(
            remark_block(Block::Heading(1), "- "),
            Some((Block::Bullet, String::new(), 2))
        );
        assert_eq!(remark_block(Block::Bullet, "- item"), None);
        assert_eq!(remark_block(Block::Text, "words"), None);
        assert_eq!(remark_block(Block::Code, "# "), None);
    }

    // Every mark the pane draws lands on the text it belongs to, and nothing else.
    #[test]
    fn a_mark_covers_its_own_words() {
        let body = "Some **bold** and *slanted* and `code`";
        let drawn = block_draw(Block::Text, body, &k());

        assert!(covers(&drawn, body, "bold"), "bold is not drawn bold");
        assert!(
            covers(&drawn, body, "slanted"),
            "italic is not drawn slanted"
        );
        assert!(covers(&drawn, body, "code"), "code is not drawn as code");
    }

    // An empty heading draws a zero-width space at its size, so the line measures tall and the
    // caret in it takes the heading's height.
    #[test]
    fn an_empty_heading_keeps_a_glyph_at_its_own_size() {
        let drawn = block_draw(Block::Heading(1), " ", &k());

        assert_eq!(drawn.shown.len(), 1, "an empty heading drew no glyph");
        assert!(drawn.hidden.is_empty(), "an empty heading hid its space");
        assert!(
            drawn
                .spans
                .iter()
                .any(|span| span.size == Some(heading_size(1))),
            "an empty heading drew at no size"
        );

        let worded = block_draw(Block::Heading(1), "Title", &k());

        assert!(worded.hidden.is_empty());
        assert!(
            worded
                .spans
                .iter()
                .any(|span| span.size == Some(heading_size(1)))
        );
    }

    // A mark stays inside the text it draws, so a span never reaches past the field.
    #[test]
    fn no_span_reaches_past_the_text() {
        let body = "Some **bold** and `code` and a [link](https://example.com)";

        for drawn in [
            block_draw(Block::Text, body, &k()),
            block_draw(Block::Code, "let x = 1;", &k()),
        ] {
            for span in &drawn.spans {
                assert!(span.start <= span.end, "a span runs backwards");
                assert!(
                    (span.end as usize) <= body.len(),
                    "a span reaches past the text"
                );
            }
        }
    }

    // A block read as text shows its words without the inline marks, its styling lands on those
    // words, and a press on the read text maps back onto the block's own text.
    #[test]
    fn a_read_block_takes_its_marks_out() {
        let read = block_read(Block::Text, "Some **bold** and `code`", &k());

        assert_eq!(read.shown, "Some bold and code");
        assert!(
            read.spans
                .iter()
                .any(|span| span.start == 5 && span.end == 9),
            "bold lost its place: {:?}",
            read.spans
        );
        let body = "Some **bold** and `code`";

        assert_eq!(read.raw_at(body, 5), 7);
        assert_eq!(read.raw_end(body, 9), 11);
        assert_eq!(read.raw_at(body, 9), 13);
    }

    // A mark wraps the selection, and a second press takes it off again.
    #[test]
    fn a_mark_wraps_and_unwraps_the_selection() {
        let body = "alpha beta";
        let at = body.find("beta").unwrap();
        let (text, a, b) = toggle_mark(body, at, at + 4, "**", "**");

        assert_eq!(text, "alpha **beta**");
        assert_eq!(&text[a..b], "beta");

        let (back, a, b) = toggle_mark(&text, a, b, "**", "**");

        assert_eq!(back, "alpha beta");
        assert_eq!(&back[a..b], "beta");
    }

    // Italic inside bold is its own mark, so the two never take each other off.
    #[test]
    fn italic_inside_bold_is_a_mark_of_its_own() {
        let body = "**beta**";
        let (text, a, b) = toggle_mark(body, 2, 6, "*", "*");

        assert_eq!(text, "***beta***");
        assert_eq!(&text[a..b], "beta");

        let (back, a, b) = toggle_mark(&text, a, b, "*", "*");

        assert_eq!(back, "**beta**");
        assert_eq!(&back[a..b], "beta");
    }

    // Bold and italic on one word share one run of stars, and a mark nested in another word
    // still draws and hides its own stars.
    #[test]
    fn bold_and_italic_nest_in_star_runs() {
        let k = k();
        let body = "***word***";
        let drawn = block_draw(Block::Text, body, &k);

        assert!(
            drawn.spans.iter().any(|span| span.start == 3
                && span.end == 7
                && span.italic
                && span.weight == Some(600.0)),
            "the word lost its bold italic: {:?}",
            drawn.spans
        );
        assert!(!block_read(Block::Text, body, &k).shown.contains('*'));

        let mixed = "**hello *world***";
        let drawn = block_draw(Block::Text, mixed, &k);
        let world = mixed.find("world").unwrap() as u32;

        assert!(
            drawn
                .spans
                .iter()
                .any(|span| span.start == world && span.end == world + 5 && span.italic),
            "the inner italic missed its words: {:?}",
            drawn.spans
        );
        assert!(!block_read(Block::Text, mixed, &k).shown.contains('*'));

        // A selection with air around it wraps only the words.
        let (text, a, b) = toggle_mark("one two", 3, 8, "*", "*");
        assert_eq!(text, "one *two*");
        assert_eq!(&text[a..b], "two");
    }

    // Strikethrough and underline each land on their words and keep their marks out.
    #[test]
    fn a_strike_and_an_underline_cover_their_words() {
        let k = k();
        let drawn = block_draw(Block::Text, "say ~~no~~ and <u>yes</u>", &k);

        assert!(
            drawn
                .strikes
                .iter()
                .any(|range| &"say ~~no~~ and <u>yes</u>"[range.clone()] == "no"),
            "the strike missed its words: {:?}",
            drawn.strikes
        );
        let yes = "say ~~no~~ and <u>yes</u>".find("yes").unwrap() as u32;

        assert!(
            drawn
                .spans
                .iter()
                .any(|span| span.start == yes && span.end == yes + 3 && span.underline.is_some()),
            "the underline missed its words: {:?}",
            drawn.spans
        );
        assert!(
            !block_read(Block::Text, "say ~~no~~ and <u>yes</u>", &k)
                .shown
                .contains("~~")
        );
    }

    // Heading 5 and 6 keep their own names, so a legacy body with ##### still draws and reloads
    // at its own step under the menus that stop at Heading 4.
    #[test]
    fn headings_five_and_six_keep_their_names() {
        assert_eq!(Block::of_line("##### five"), Block::Heading(5));
        assert_eq!(
            Block::from_name(Block::Heading(5).name()),
            Some(Block::Heading(5))
        );
        assert_eq!(Block::of_line("###### six"), Block::Heading(6));
        assert_eq!(
            Block::from_name(Block::Heading(6).name()),
            Some(Block::Heading(6))
        );
        assert_eq!(
            remark_block(Block::Text, "##### "),
            Some((Block::Heading(5), String::new(), 6))
        );
    }

    // Clearing formatting keeps literal stars and underscores that were never marks.
    #[test]
    fn clearing_keeps_literal_characters() {
        let (plain, _, _) = clear_marks("my_variable_name and 2 * 3 * 4", 0, 28);
        assert_eq!(plain, "my_variable_name and 2 * 3 * 4");

        let (bold, _, _) = clear_marks("**bold** stays", 0, 15);
        assert_eq!(bold, "bold stays");
    }

    // A mark nests inside another one.
    #[test]
    fn a_strike_shows_inside_an_underline() {
        let drawn = block_draw(Block::Text, "<u>~~no~~</u>", &k());

        assert_eq!(drawn.strikes.len(), 1);
        assert!(
            drawn.spans.iter().any(|span| span.underline.is_some()),
            "the underline missed its words"
        );
    }

    // Clear formatting takes off the marks around and inside the selection, and keeps the words.
    #[test]
    fn clearing_a_selection_takes_every_mark_off() {
        let body = "**bold** and ~~gone~~ and <u>line</u>";
        let (plain, a, b) = clear_marks(body, 0, body.len());

        assert_eq!(plain, "bold and gone and line");
        assert_eq!(&plain[a..b], "bold and gone and line");

        let (one, _, _) = clear_marks("**bold** plain", 0, 8);
        assert_eq!(one, "bold plain");
    }
}
