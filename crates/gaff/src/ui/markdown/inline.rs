use rune::Span;
use rune_kit::Kit;

use super::draw::BlockDraw;
use crate::theme::space;

// Inline marks, one pass over the line: code, bold, italic, and a link's target.

pub(super) fn inline(line: &str, from: usize, k: &Kit, out: &mut BlockDraw) {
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
pub(super) fn star_close(line: &str, open_at: usize, ch: char) -> Option<usize> {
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
