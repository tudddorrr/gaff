use super::Block;
use crate::theme::font;

/// The kind change a mark typed at the head of a block's text asks for, and the text that is left
/// after the mark. A block that already is that kind answers none.
pub fn remark_block(kind: Block, text: &str) -> Option<(Block, String, usize)> {
    match kind {
        Block::Code | Block::Table | Block::Image | Block::Video | Block::Divider => return None,
        _ => {}
    }

    if text.trim() == "---" {
        return Some((Block::Divider, String::new(), text.len()));
    }

    if kind == Block::Bullet
        && let Some((checked, len)) = task_mark(text)
    {
        return Some((Block::Task(checked), text[len..].to_string(), len));
    }

    let (next, mark) = prefix(text)?;

    if next.same_kind(kind) {
        return None;
    }

    Some((next, text[mark..].to_string(), mark))
}

// The `[ ]` or `[x]` a task item opens with, and the space after it.
pub(super) fn task_mark(text: &str) -> Option<(bool, usize)> {
    for (mark, checked) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
        if let Some(rest) = text.strip_prefix(mark)
            && rest.starts_with(' ')
        {
            return Some((checked, mark.len() + 1));
        }
    }

    None
}

// A task mark typed at the head of a line: `- [ ] ` or `- [x] `.
fn task_line(line: &str) -> Option<(bool, usize)> {
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker)
            && let Some((checked, len)) = task_mark(rest)
        {
            return Some((checked, marker.len() + len));
        }
    }

    None
}

// The kind a line's typed mark asks for and how many bytes the mark takes.
pub(super) fn prefix(line: &str) -> Option<(Block, usize)> {
    if let Some((hashes, _, _)) = heading(line) {
        return Some((Block::Heading(hashes), hashes + 1));
    }

    if let Some(len) = quote_mark(line) {
        return Some((Block::Quote, len));
    }

    if let Some((checked, len)) = task_line(line) {
        return Some((Block::Task(checked), len));
    }

    if let Some(len) = list_mark(line) {
        let kind = match line[..len].starts_with(|c: char| c.is_ascii_digit()) {
            true => Block::Numbered,
            false => Block::Bullet,
        };

        return Some((kind, len));
    }

    None
}

// The `>` a quote opens with, and the space after it.
pub(super) fn quote_mark(line: &str) -> Option<usize> {
    let rest = line.strip_prefix('>')?;

    Some(line.len() - rest.len() + usize::from(rest.starts_with(' ')))
}

// A list item's mark and the space after it, or none.
pub(super) fn list_mark(line: &str) -> Option<usize> {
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
pub(super) fn heading(line: &str) -> Option<(usize, f32, &str)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();

    if hashes == 0 || hashes > 6 || !line[hashes..].starts_with(' ') {
        return None;
    }

    Some((hashes, heading_size(hashes), &line[hashes + 1..]))
}
