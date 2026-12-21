use super::inline::star_close;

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
