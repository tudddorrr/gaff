//! The two menus that stand over the document: the one a selection opens, and the one a typed
//! slash opens. Both are drawn at the place the pointer or the caret says.

use rune::{Cx, El, row, text};
use rune_kit::Kit;

use crate::icons as marks;
use crate::screen::{Mark, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};
use crate::ui::markdown::{self, Block};

mod keys;
mod link;
mod selection;
mod slash;

pub use keys::on_key;

// The formatting marks stand in a four-column grid, so their buttons keep one rhythm however
// many marks the menu holds.
pub(super) const MARK_COLUMNS: usize = 4;

/// The words a block goes by in both menus, and in the placeholder an empty block draws.
pub fn label(block: Block) -> Message {
    match block {
        Block::Text => Message::TextBlock,
        Block::Heading(level) => Message::Heading(level),
        Block::Bullet => Message::BulletedList,
        Block::Numbered => Message::NumberedList,
        Block::Quote => Message::QuoteBlock,
        Block::Code => Message::Code,
        Block::Table => Message::TableBlock,
        Block::Image => Message::ImageBlock,
        Block::Video => Message::VideoBlock,
    }
}

/// The blocks a query finds, in the order the menu lists them.
pub fn hits(query: &str) -> Vec<Block> {
    let query = query.trim().to_lowercase();

    markdown::BLOCKS
        .into_iter()
        .filter(|block| words::text(label(*block)).to_lowercase().contains(&query))
        .collect()
}

/// The icon a block goes by in both menus: the mark a person meets in Notion, drawn on Tabler's
/// grid.
pub fn block_icon(block: Block) -> &'static rune::Icon {
    match block {
        Block::Text => &marks::TEXT,
        Block::Heading(1) => &marks::HEADING_1,
        Block::Heading(2) => &marks::HEADING_2,
        Block::Heading(3) => &marks::HEADING_3,
        Block::Heading(_) => &marks::HEADING_4,
        Block::Bullet => &marks::LIST,
        Block::Numbered => &marks::LIST_NUMBERS,
        Block::Quote => &marks::QUOTE,
        Block::Code => &marks::CODE,
        Block::Table => &marks::TABLE,
        Block::Image => &marks::IMAGE,
        Block::Video => &marks::VIDEO,
    }
}

/// The icon a mark goes by in the selection menu.
pub fn mark_icon(mark: Mark) -> &'static rune::Icon {
    match mark {
        Mark::Bold => &marks::BOLD,
        Mark::Italic => &marks::ITALIC,
        Mark::Underline => &marks::UNDERLINE,
        Mark::Strike => &marks::STRIKE,
        Mark::Code => &marks::CODE,
        Mark::Link => &marks::LINK,
        Mark::Clear => &marks::CLEAR,
    }
}

/// The words a mark goes by in the selection menu.
pub fn mark_label(mark: Mark) -> Message {
    match mark {
        Mark::Bold => Message::Bold,
        Mark::Italic => Message::Italic,
        Mark::Underline => Message::Underline,
        Mark::Strike => Message::Strikethrough,
        Mark::Code => Message::Code,
        Mark::Link => Message::Link,
        Mark::Clear => Message::ClearFormatting,
    }
}

/// The menus and the placeholder, as layers over the window: each is placed from a window point
/// the field reports, so they stand in the window's own corner and not inside the pane.
pub fn overlays(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Vec<El> {
    let mut out = Vec::new();

    if let Some(names) = here(s, k, cx) {
        out.push(names);
    }

    let mut cards = selection::selection_menu(s, k, cx);

    if let Some(cards) = cards.as_mut() {
        out.push(cards.remove(0));
    }

    if let Some(menu) = slash::slash_menu(s, k, cx) {
        out.push(menu);
    }

    if let Some(prompt) = link::link_prompt(s, k, cx) {
        out.push(prompt);
    }

    if let Some(pop) = link::link_hover_pop(s, k, cx) {
        out.push(pop);
    }

    // The block list sits over the link popover when both stand.
    if let Some(cards) = cards {
        out.extend(cards);
    }

    if let Some(hint) = slash::placeholder(s, k, cx) {
        out.push(hint);
    }

    out
}

// The names of the other people in the room. They stand in the document's top padding, on
// the column's right edge, so they never push the title down and never scroll with the text.
// An agent stands in the floating bar at the foot of the document instead, with what it is doing.
fn here(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    let names: Vec<El> = s
        .peers
        .iter()
        .filter(|peer| !peer.agent)
        .map(|peer| {
            text(peer_name(peer))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .max_lines(1)
        })
        .collect();

    if names.is_empty() {
        return None;
    }

    let doc = cx.window_layout("doc")?;

    Some(
        row()
            .key("here")
            .absolute(doc[0], doc[1])
            .w(doc[2])
            .h(theme::BAR_HEIGHT)
            .px(space::XXXL)
            .items_center()
            .justify_end()
            .gap(space::SM)
            .children(names),
    )
}

fn peer_name(peer: &crate::sync::Peer) -> String {
    match peer.name.trim() {
        "" => words::text(Message::Someone).into_owned(),
        name => name.to_string(),
    }
}
