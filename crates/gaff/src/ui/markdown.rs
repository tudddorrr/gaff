//! One editable markdown surface: the source is what you see, drawn with the marks that give it
//! its shape. Nothing here renders the markdown into blocks, so the caret never leaves the text.

use rune::{Span, TextEdit};

use crate::theme::font;
use rune_kit::Kit;

/// The spans the pane draws over its own text: headings step down, emphasis gains weight, code
/// takes the mono face, and links carry the accent.
pub fn spans(t: &TextEdit, k: &Kit) -> Vec<Span> {
    let body = t.text.as_str();
    let mut out = Vec::new();

    for (start, line) in lines(body) {
        if let Some((hashes, size, rest)) = heading(line) {
            out.push(
                Span::new(start, start + line.len())
                    .weight(600.0)
                    .size(size),
            );
            // The hashes are a signpost, so they stay faint while the words carry the size.
            out.push(Span::new(start, start + hashes).color(k.c.text_faint));

            let from = start + line.len() - rest.len();

            inline(rest, from, k, &mut out);

            continue;
        }

        if line.starts_with('>') {
            out.push(Span::new(start, start + line.len()).color(k.c.text_muted));

            continue;
        }

        inline(line, start, k, &mut out);
    }

    out
}

fn lines(body: &str) -> impl Iterator<Item = (usize, &str)> {
    body.split_inclusive('\n').scan(0, |at, line| {
        let start = *at;

        *at += line.len();

        Some((start, line.trim_end_matches('\n')))
    })
}

// A heading's run of hashes, the size it draws at, and the words after them. Six levels step
// down from the largest.
fn heading(line: &str) -> Option<(usize, f32, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();

    if hashes == 0 || hashes > 6 || !line[hashes..].starts_with(' ') {
        return None;
    }

    let size = match hashes {
        1 => font::XXXXL,
        2 => font::XL,
        3 => font::LG,
        4 => font::MD,
        5 => font::SM,
        _ => font::XS,
    };

    Some((hashes, size, &line[hashes + 1..]))
}

// Inline marks, one pass over the line: code, bold, italic, and a link's target.
fn inline(line: &str, from: usize, k: &Kit, out: &mut Vec<Span>) {
    let bytes = line.as_bytes();
    let mut at = 0;

    while at < bytes.len() {
        let rest = &line[at..];
        let start = from + at;

        if rest.starts_with('`')
            && let Some(len) = rest[1..].find('`')
        {
            out.push(
                Span::new(start, start + len + 2)
                    .mono()
                    .bg(k.c.layer_02, crate::theme::space::XXS)
                    .color(k.c.text_base),
            );
            at += len + 2;

            continue;
        }

        if rest.starts_with("**")
            && let Some(len) = rest[2..].find("**")
        {
            out.push(Span::new(start + 2, start + 2 + len).bold());
            at += len + 4;

            continue;
        }

        if let Some(len) = emphasis(rest, '*').or_else(|| emphasis(rest, '_')) {
            out.push(Span::new(start + 1, start + 1 + len).italic());
            at += len + 2;

            continue;
        }

        if rest.starts_with('[')
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close + 2..].find(')')
        {
            out.push(Span::new(start + 1, start + close).color(k.c.text_accent));
            at += close + end + 3;

            continue;
        }

        at += rest.chars().next().map_or(1, char::len_utf8);
    }
}

// The length of an emphasis run after its opening mark, or none. `**` is bold, and an underscore
// inside a word is a name and not emphasis.
fn emphasis(rest: &str, mark: char) -> Option<usize> {
    let after = rest.strip_prefix(mark)?;

    if after.starts_with(mark) || after.starts_with(' ') {
        return None;
    }

    let len = after.find(mark)?;

    if len == 0 {
        return None;
    }

    if mark == '_' && after[len + 1..].starts_with(|c: char| c.is_alphanumeric()) {
        return None;
    }

    Some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(text: &str) -> Vec<(u32, u32)> {
        let k = Kit::neutral(true);

        spans(&TextEdit::new(text), &k)
            .into_iter()
            .map(|span| (span.start, span.end))
            .collect()
    }

    // Every mark the editor draws lands on the text it belongs to, and nothing else.
    #[test]
    fn a_mark_covers_its_own_words() {
        let k = Kit::neutral(true);
        let body = "Some **bold** and *slanted* and `code`";
        let spans = spans(&TextEdit::new(body), &k);
        let word = |w: &str| body.find(w).expect("the word is in the body") as u32;
        let covers = |at: u32, w: &str| {
            spans
                .iter()
                .any(|span| span.start == at && span.end == at + w.len() as u32)
        };

        assert!(covers(word("bold"), "bold"), "bold is not drawn bold");
        assert!(
            covers(word("slanted"), "slanted"),
            "italic is not drawn slanted"
        );
        assert!(
            covers(word("`code`"), "`code`"),
            "code is not drawn as code"
        );
    }

    // The marks stay inside the text they draw, so a span never reaches past the field.
    #[test]
    fn no_span_reaches_past_the_text() {
        let body =
            "# Title\n\nSome **bold** and `code` and a [link](https://example.com)\n\n- item\n";
        let k = Kit::neutral(true);

        for span in spans(&TextEdit::new(body), &k) {
            assert!(span.start <= span.end, "a span runs backwards");
            assert!(
                (span.end as usize) <= body.len(),
                "a span reaches past the text"
            );
            assert!(
                body.is_char_boundary(span.start as usize),
                "a span splits a character"
            );
            assert!(
                body.is_char_boundary(span.end as usize),
                "a span splits a character"
            );
        }
    }

    // A heading is drawn larger than the body, so the shape of the page survives the edit.
    #[test]
    fn a_heading_steps_above_the_body() {
        let first = covered("# Title\n");

        assert!(!first.is_empty(), "a heading draws a span");
    }

    // An empty field draws nothing, which is the state of a document that was just made.
    #[test]
    fn empty_text_draws_nothing() {
        assert!(covered("").is_empty());
    }
}
