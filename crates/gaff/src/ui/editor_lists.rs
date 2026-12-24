use rune::{El, col};
use rune_kit::Kit;

use super::editor::block_view;
use super::markdown;
use crate::screen::{LiveBlock, Screen};
use crate::theme::space;

// The number each ordered item takes, counted per nesting level and restarted when a shallower
// item or another kind interrupts its level.
pub(super) fn numbers(blocks: &[LiveBlock]) -> Vec<usize> {
    let mut numbers = vec![0usize; blocks.len()];
    let mut counters = [0usize; crate::screen::MAX_LIST_DEPTH as usize + 1];

    for (index, block) in blocks.iter().enumerate() {
        if !block.kind.is_list() {
            counters.fill(0);
            continue;
        }

        let depth = (block.depth as usize).min(counters.len() - 1);

        for counter in counters.iter_mut().skip(depth + 1) {
            *counter = 0;
        }

        if matches!(block.kind, markdown::Block::Numbered) {
            counters[depth] += 1;
            numbers[index] = counters[depth];
        } else {
            counters[depth] = 0;
        }
    }

    numbers
}

// The mark an ordered item draws at its depth: decimal, then lowercase letters, then lowercase
// roman numerals, then decimal again.
pub(super) fn ordered_mark(number: usize, depth: u8) -> String {
    match depth % 3 {
        0 => format!("{number}."),
        1 => format!("{}.", letters(number)),
        _ => format!("{}.", roman(number)),
    }
}

fn letters(mut number: usize) -> String {
    let mut out = String::new();

    while number > 0 {
        number -= 1;
        out.push((b'a' + (number % 26) as u8) as char);
        number /= 26;
    }

    out.chars().rev().collect()
}

fn roman(mut number: usize) -> String {
    if number > 3999 {
        return number.to_string();
    }

    const TABLE: [(usize, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();

    for (value, mark) in TABLE {
        while number >= value {
            out.push_str(mark);
            number -= value;
        }
    }

    out
}

// Mirrors `group`: each read text path lets a shift repaint a selection the runtime drops.
pub(super) fn list_paths(blocks: &[LiveBlock], mut visit: impl FnMut(&str, String)) {
    let mut index = 0;

    while index < blocks.len() {
        if !blocks[index].kind.is_list() {
            index += 1;
            continue;
        }

        let run = format!("lists-{}", blocks[index].id);

        while index < blocks.len() && blocks[index].kind.is_list() {
            let depth = blocks[index].depth;
            let Some(family) = blocks[index].kind.list_family() else {
                break;
            };

            walk_paths(blocks, &mut index, depth, family, &run, &mut visit);
        }
    }
}

fn walk_paths(
    blocks: &[LiveBlock],
    index: &mut usize,
    depth: u8,
    family: u8,
    base: &str,
    visit: &mut impl FnMut(&str, String),
) {
    let Some(start) = blocks.get(*index) else {
        return;
    };
    let group = format!("{base}/list-{}", start.id);

    while *index < blocks.len() {
        let at = *index;
        let block = &blocks[at];

        if !block.kind.is_list() || block.depth != depth || block.kind.list_family() != Some(family)
        {
            break;
        }

        let id = block.id.clone();
        let item = format!("{group}/item-{id}");

        visit(
            &id,
            format!("{item}/wrap-{id}/#0/list-row/list-field/body-{id}/read-{id}"),
        );
        *index += 1;

        while *index < blocks.len() {
            let next = &blocks[*index];

            if !next.kind.is_list() || next.depth <= depth {
                break;
            }

            let child_depth = next.depth;
            let Some(child_family) = next.kind.list_family() else {
                break;
            };

            walk_paths(blocks, index, child_depth, child_family, &item, visit);
        }
    }
}

// One list family at one depth, with each item's deeper lists tucked under the item above it.
// The list's key names its first item, so a select-all on any item takes the whole nested list.
pub(super) fn group(
    s: &Screen,
    k: &Kit,
    numbers: &[usize],
    index: &mut usize,
    depth: u8,
    family: u8,
) -> El {
    let start = *index;
    let mut items: Vec<El> = Vec::new();

    while *index < s.blocks.len() {
        let at = *index;
        let block = &s.blocks[at];

        if !block.kind.is_list() || block.depth != depth || block.kind.list_family() != Some(family)
        {
            break;
        }

        let id = block.id.clone();
        let row_view = block_view(s, k, at, numbers[at]);

        *index += 1;

        let mut nested: Vec<El> = Vec::new();

        while *index < s.blocks.len() {
            let next = &s.blocks[*index];

            if !next.kind.is_list() || next.depth <= depth {
                break;
            }

            let child_depth = next.depth;
            let Some(child_family) = next.kind.list_family() else {
                break;
            };

            nested.push(group(s, k, numbers, index, child_depth, child_family));
        }

        let mut children = vec![row_view];

        children.extend(nested);
        items.push(
            col()
                .key(format!("item-{id}"))
                .w_full()
                .gap(space::XS)
                .children(children),
        );
    }

    col()
        .key(format!("list-{}", s.blocks[start].id))
        .w_full()
        .gap(space::XS)
        .children(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_marks_cycle_by_depth() {
        assert_eq!(ordered_mark(1, 0), "1.");
        assert_eq!(ordered_mark(12, 0), "12.");
        assert_eq!(ordered_mark(1, 1), "a.");
        assert_eq!(ordered_mark(26, 1), "z.");
        assert_eq!(ordered_mark(27, 1), "aa.");
        assert_eq!(ordered_mark(1, 2), "i.");
        assert_eq!(ordered_mark(4, 2), "iv.");
        assert_eq!(ordered_mark(9, 2), "ix.");
        assert_eq!(ordered_mark(14, 2), "xiv.");
        assert_eq!(ordered_mark(1, 3), "1.");
        assert_eq!(ordered_mark(2, 4), "b.");
        assert_eq!(ordered_mark(3, 5), "iii.");
    }
}
