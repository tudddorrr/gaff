use super::inline::{Frame, TokenKind, scan_emphasis, skip_inline, token};

/// The mark pairs Clear formatting takes off, in the order it tries them.
pub const MARK_PAIRS: [(&str, &str); 6] = [
    ("**", "**"),
    ("~~", "~~"),
    ("<u>", "</u>"),
    ("_", "_"),
    ("*", "*"),
    ("`", "`"),
];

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

// Where the mark `open`/`close` wraps `a..b`: opening start and length, closing start and length.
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
            if let Some(next) = skip_inline(body, at, true) {
                at = next;

                continue;
            }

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

    if ch == '`' {
        let mut frames: Vec<Frame> = Vec::new();
        let mut pos = 0;

        while pos < len {
            if let Some(next) = skip_inline(body, pos, false) {
                pos = next;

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

            if let Some(frame) = frames.pop() {
                if frame.content_start <= a && b <= pos {
                    return Some((frame.open_start, 1, pos, 1));
                }
            } else {
                frames.push(Frame {
                    open_start: pos,
                    need: 1,
                    content_start: pos + 1,
                });
            }

            pos += run * ch.len_utf8();
        }

        return None;
    }

    let mut frames: Vec<Frame> = Vec::new();

    scan_emphasis(body, ch, 0, &mut frames, |frame, segment_start, _| {
        let styled = match need_mark {
            1 => frame.need == 1 || frame.need >= 3,
            2 => frame.need >= 2,
            _ => frame.need >= need_mark,
        };

        if styled && frame.content_start <= a && b <= segment_start {
            let close_remove = segment_start + frame.need - need_mark;

            Some((frame.open_start, need_mark, close_remove, need_mark))
        } else {
            None
        }
    })
}

/// Whether the selection already carries the mark, which the menu draws as pressed.
pub fn carries_mark(body: &str, a: usize, b: usize, open: &str, close: &str) -> bool {
    mark_span(body, a, b, open, close).is_some()
}

fn take_off(
    body: &str,
    a: usize,
    b: usize,
    open_at: usize,
    open_len: usize,
    close_at: usize,
    close_len: usize,
) -> (String, usize, usize) {
    let mut next = String::with_capacity(body.len().saturating_sub(open_len + close_len));

    next.push_str(&body[..open_at]);
    next.push_str(&body[open_at + open_len..close_at]);
    next.push_str(&body[close_at + close_len..]);

    (next, a - open_len, b - open_len)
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
        return take_off(body, a, b, open_at, open_len, close_at, close_len);
    }

    let mut next = String::with_capacity(body.len() + open.len() + close.len());

    next.push_str(&body[..a]);
    next.push_str(open);
    next.push_str(&body[a..b]);
    next.push_str(close);
    next.push_str(&body[b..]);

    (next, a + open.len(), b + open.len())
}

// The mark tokens gone from a stretch of text; links keep their labels and code spans their words.
fn without_inline_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;

    while at < text.len() {
        if let Some(found) = token(text, at) {
            match found.kind {
                TokenKind::Code { inner, .. } => out.push_str(inner),
                TokenKind::Link { label, .. } => out.push_str(&without_inline_marks(label)),
                TokenKind::Underline { inner, .. }
                | TokenKind::Strike { inner, .. }
                | TokenKind::Emphasis { inner, .. } => out.push_str(&without_inline_marks(inner)),
            }

            at = found.end;
            continue;
        }

        let first = text[at..].chars().next().unwrap_or(' ');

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

        for (open, close) in MARK_PAIRS {
            if let Some((open_at, open_len, close_at, close_len)) =
                mark_span(&text, a, b, open, close)
            {
                let (next, from, to) =
                    take_off(&text, a, b, open_at, open_len, close_at, close_len);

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
