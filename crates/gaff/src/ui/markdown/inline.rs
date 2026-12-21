use rune::Span;
use rune_kit::Kit;

use super::draw::BlockDraw;
use crate::theme::space;

// The byte after a code span or link address that starts at `at`, when the scan skips it.
pub(super) fn skip_inline(line: &str, at: usize, skip_code: bool) -> Option<usize> {
    let rest = &line[at..];

    if skip_code
        && rest.starts_with('`')
        && let Some(next) = rest[1..].find('`')
    {
        return Some(at + next + 2);
    }

    if rest.starts_with("](")
        && let Some(next) = rest[2..].find(')')
    {
        return Some(at + next + 3);
    }

    None
}

pub(super) struct Frame {
    pub open_start: usize,
    pub need: usize,
    pub content_start: usize,
}

// Walks the runs of `ch` in `line` from `from`, skipping code spans and link addresses, and
// matches each closing run against the open frames from the top down. `matched` receives the
// popped frame, the closing run's start offset within it, and the frames left after the pop.
pub(super) fn scan_emphasis<R>(
    line: &str,
    ch: char,
    from: usize,
    frames: &mut Vec<Frame>,
    mut matched: impl FnMut(&Frame, usize, &[Frame]) -> Option<R>,
) -> Option<R> {
    let len = line.len();
    let mut pos = from;

    while pos < len {
        if let Some(next) = skip_inline(line, pos, true) {
            pos = next;
            continue;
        }

        let rest = &line[pos..];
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
        let words = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let can_open = !space(after) && !(ch == '_' && words(before));
        let can_close = !space(before) && !(ch == '_' && words(after));
        let mut left = run;
        let mut consumed = 0;

        while can_close && left > 0 {
            let Some(frame) = frames.last() else {
                break;
            };

            if left < frame.need {
                break;
            }

            let Some(frame) = frames.pop() else {
                break;
            };
            let segment_start = pos + consumed;

            if let Some(result) = matched(&frame, segment_start, frames) {
                return Some(result);
            }

            consumed += frame.need * ch.len_utf8();
            left -= frame.need;
        }

        if left > 0 && can_open {
            let open_start = pos + consumed;

            frames.push(Frame {
                open_start,
                need: left,
                content_start: open_start + left * ch.len_utf8(),
            });
        }

        pos += run * ch.len_utf8();
    }

    None
}

pub(super) enum TokenKind<'a> {
    Code {
        inner: &'a str,
        inner_at: usize,
    },
    Emphasis {
        run: usize,
        inner: &'a str,
        inner_at: usize,
        close: usize,
    },
    Strike {
        inner: &'a str,
        inner_at: usize,
    },
    Underline {
        inner: &'a str,
        inner_at: usize,
    },
    Link {
        label: &'a str,
        label_at: usize,
        url: &'a str,
        close: usize,
    },
}

pub(super) struct Token<'a> {
    pub kind: TokenKind<'a>,
    pub end: usize,
}

// The inline mark token at `at`: code, emphasis, strike, underline or link.
pub(super) fn token(line: &str, at: usize) -> Option<Token<'_>> {
    let rest = &line[at..];

    if rest.starts_with('`')
        && let Some(len) = rest[1..].find('`')
    {
        return Some(Token {
            kind: TokenKind::Code {
                inner: &rest[1..1 + len],
                inner_at: at + 1,
            },
            end: at + len + 2,
        });
    }

    let first = rest.chars().next()?;

    if (first == '*' || first == '_')
        && let Some(close) = star_close(line, at, first)
    {
        let run = rest.chars().take_while(|c| *c == first).count();

        return Some(Token {
            kind: TokenKind::Emphasis {
                run,
                inner: &line[at + run..close],
                inner_at: at + run,
                close,
            },
            end: close + run,
        });
    }

    if rest.starts_with("~~")
        && let Some(len) = rest[2..].find("~~")
    {
        return Some(Token {
            kind: TokenKind::Strike {
                inner: &rest[2..2 + len],
                inner_at: at + 2,
            },
            end: at + len + 4,
        });
    }

    if rest.starts_with("<u>")
        && let Some(len) = rest[3..].find("</u>")
    {
        return Some(Token {
            kind: TokenKind::Underline {
                inner: &rest[3..3 + len],
                inner_at: at + 3,
            },
            end: at + len + 7,
        });
    }

    if rest.starts_with('[')
        && let Some(close) = rest.find("](")
        && let Some(end) = rest[close + 2..].find(')')
    {
        return Some(Token {
            kind: TokenKind::Link {
                label: &rest[1..close],
                label_at: at + 1,
                url: &rest[close + 2..close + 2 + end],
                close,
            },
            end: at + close + end + 3,
        });
    }

    None
}

pub(super) fn inline(line: &str, from: usize, k: &Kit, out: &mut BlockDraw) {
    let mut at = 0;

    while at < line.len() {
        if let Some(found) = token(line, at) {
            let start = from + at;

            match found.kind {
                TokenKind::Code { inner, inner_at } => {
                    let inner_start = from + inner_at;
                    let inner_end = inner_start + inner.len();

                    out.spans.push(
                        Span::new(inner_start, inner_end)
                            .mono()
                            .bg(k.c.layer_02, space::XXS)
                            .color(k.c.text_base),
                    );
                    out.hide(start, inner_start);
                    out.hide(inner_end, from + found.end);
                }
                TokenKind::Emphasis {
                    run,
                    inner,
                    inner_at,
                    close,
                } => {
                    let inner_start = from + inner_at;
                    let span = Span::new(inner_start, from + close);
                    let styled = match run {
                        1 => span.italic(),
                        2 => span.bold(),
                        _ => span.bold().italic(),
                    };

                    out.spans.push(styled);
                    out.hide(start, inner_start);
                    out.hide(from + close, from + found.end);
                    inline(inner, inner_start, k, out);
                }
                TokenKind::Strike { inner, inner_at } => {
                    let inner_start = from + inner_at;

                    out.strikes.push(inner_start..inner_start + inner.len());
                    out.hide(start, inner_start);
                    out.hide(inner_start + inner.len(), from + found.end);
                    inline(inner, inner_start, k, out);
                }
                TokenKind::Underline { inner, inner_at } => {
                    let inner_start = from + inner_at;

                    out.spans.push(
                        Span::new(inner_start, inner_start + inner.len()).underline(k.c.text_base),
                    );
                    out.hide(start, inner_start);
                    out.hide(inner_start + inner.len(), from + found.end);
                    inline(inner, inner_start, k, out);
                }
                TokenKind::Link {
                    label,
                    label_at,
                    url,
                    close,
                } => {
                    let label_start = from + label_at;
                    let close_at = start + close;

                    out.spans.push(
                        Span::new(label_start, label_start + label.len()).color(k.c.text_accent),
                    );
                    out.links.push((
                        label_start..label_start + label.len(),
                        start..from + found.end,
                        url.to_string(),
                    ));
                    out.hide(start, label_start);
                    out.hide(close_at, from + found.end);
                    inline(label, label_start, k, out);
                }
            }

            at = found.end;
            continue;
        }

        let next = line[at..].chars().next().unwrap_or(' ');

        at += next.len_utf8();
    }
}

// The closing run that matches the emphasis run at `open_at`, with nested runs closing inside it.
pub(super) fn star_close(line: &str, open_at: usize, ch: char) -> Option<usize> {
    let open_run = line[open_at..].chars().take_while(|c| *c == ch).count();
    let open_start = open_at + open_run * ch.len_utf8();
    let mut frames = vec![Frame {
        open_start: open_at,
        need: open_run,
        content_start: open_start,
    }];

    scan_emphasis(line, ch, open_start, &mut frames, |_, close_at, frames| {
        frames.is_empty().then_some(close_at)
    })
}
