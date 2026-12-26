use rune::{Cx, El, TextStyle, el, icon, row, text};
use rune_kit::Kit;

use crate::icons as marks;
use crate::screen::{Mark, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};
use crate::ui::markdown::{self, Block};

pub(crate) mod code_language;
mod keys;
mod link;
mod selection;
mod slash;
pub(crate) mod title;

pub use keys::on_key;

// The formatting marks stand in a four-column grid, so their buttons keep one rhythm however
// many marks the menu holds.
pub(super) const MARK_COLUMNS: usize = 4;

// The code language button and the title field in a code block's header share one text style.
pub(super) fn code_style(k: &Kit) -> TextStyle {
    TextStyle {
        size: crate::theme::font::XS,
        line_height: 0.0,
        ..k.ty.ui
    }
}

/// The words a block goes by in both menus, and in the placeholder an empty block draws.
pub fn label(block: Block) -> Message {
    match block {
        Block::Text => Message::TextBlock,
        Block::Heading(level) => Message::Heading(level),
        Block::Bullet => Message::BulletedList,
        Block::Numbered => Message::NumberedList,
        Block::Task(_) => Message::TaskList,
        Block::Quote => Message::QuoteBlock,
        Block::Code => Message::Code,
        Block::Table => Message::TableBlock,
        Block::Image => Message::ImageBlock,
        Block::Video => Message::VideoBlock,
        Block::Divider => Message::Divider,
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
        Block::Task(_) => &marks::TASK,
        Block::Quote => &marks::QUOTE,
        Block::Code => &marks::CODE,
        Block::Table => &marks::TABLE,
        Block::Image => &marks::IMAGE,
        Block::Video => &marks::VIDEO,
        Block::Divider => &marks::DIVIDER,
    }
}

pub(super) struct MarkMeta {
    pub key: &'static str,
    pub icon: &'static rune::Icon,
    pub label: Message,
}

pub(super) fn mark_meta(mark: Mark) -> MarkMeta {
    match mark {
        Mark::Bold => MarkMeta {
            key: "mark-bold",
            icon: &marks::BOLD,
            label: Message::Bold,
        },
        Mark::Italic => MarkMeta {
            key: "mark-italic",
            icon: &marks::ITALIC,
            label: Message::Italic,
        },
        Mark::Underline => MarkMeta {
            key: "mark-underline",
            icon: &marks::UNDERLINE,
            label: Message::Underline,
        },
        Mark::Strike => MarkMeta {
            key: "mark-strike",
            icon: &marks::STRIKE,
            label: Message::Strikethrough,
        },
        Mark::Code => MarkMeta {
            key: "mark-code",
            icon: &marks::CODE,
            label: Message::Code,
        },
        Mark::Link => MarkMeta {
            key: "mark-link",
            icon: &marks::LINK,
            label: Message::Link,
        },
        Mark::Clear => MarkMeta {
            key: "mark-clear",
            icon: &marks::CLEAR,
            label: Message::ClearFormatting,
        },
    }
}

pub(super) fn icon_button(
    k: &Kit,
    key: &str,
    glyph: &'static rune::Icon,
    label: String,
    ink: rune::Color,
    fill: rune::Color,
    press: impl Fn(&mut Screen, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .size(theme::ROW_HEIGHT, theme::ROW_HEIGHT)
        .center()
        .radius(k.radius.md)
        .cursor(rune::Cursor::Pointer)
        .focusable(false)
        .fill(fill)
        .hover_fill(k.c.hover)
        .press_fill(k.c.pressed)
        .on_press(press)
        .child(icon(glyph, theme::font::MD).color(ink).a11y_hidden())
}

// Places a menu at the anchor's bottom-left edge, or above it when the window's foot leaves no
// room, inside the window's edges.
pub(super) fn place_menu(
    x: f32,
    below: f32,
    above: f32,
    width: f32,
    height: f32,
    across: f32,
    down: f32,
) -> (f32, f32) {
    let x = x.clamp(space::SM, (across - width - space::SM).max(space::SM));
    let y = match below + height + space::SM > down {
        true => above.max(theme::TOPBAR + space::SM),
        false => below,
    };

    (x, y)
}

// Places the slash menu under the caret line, or above it when the window's foot leaves no room.
// When the full menu fits neither side, it takes the roomier side and shrinks to that room, so
// it never covers the slash it was typed on.
pub(super) fn fit_menu(
    x: f32,
    caret_top: f32,
    caret_bottom: f32,
    width: f32,
    height: f32,
    across: f32,
    down: f32,
) -> (f32, f32, f32) {
    let x = x.clamp(space::SM, (across - width - space::SM).max(space::SM));
    let top = theme::TOPBAR + space::SM;
    let below_room = (down - caret_bottom - space::SM * 2.0).max(0.0);
    let above_room = (caret_top - space::SM - top).max(0.0);

    if height <= below_room {
        return (x, caret_bottom + space::SM, height);
    }

    if height <= above_room {
        return (x, caret_top - space::SM - height, height);
    }

    let below = below_room >= above_room;
    let fit = match below {
        true => below_room,
        false => above_room,
    };
    let y = match below {
        true => caret_bottom + space::SM,
        false => caret_top - space::SM - fit,
    };

    (x, y, fit)
}

/// The menus and the placeholder, as layers over the window: each is placed from a window point
/// the field reports, so they stand in the window's own corner and not inside the pane.
pub fn overlays(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Vec<El> {
    let mut out = Vec::new();

    if let Some(names) = here(s, k, cx) {
        out.push(names);
    }

    let blocks = match selection::selection_menu(s, k, cx) {
        Some((menu, blocks)) => {
            out.push(menu);

            blocks
        }
        None => None,
    };

    if let Some(menu) = slash::slash_menu(s, k, cx) {
        out.push(menu);
    }

    if s.code_language.is_some() {
        out.push(
            el().key("code-language-scrim")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(rune::Color::TRANSPARENT)
                .on_press(|s: &mut Screen, tx: &mut rune::Tx| {
                    s.close_code_language();
                    tx.instant();
                }),
        );

        if let Some(menu) = code_language::menu(s, k, cx) {
            out.push(menu);
        }
    }

    if let Some(prompt) = link::link_prompt(s, k, cx) {
        out.push(prompt);
    }

    if let Some(pop) = link::link_hover_pop(s, k, cx) {
        out.push(pop);
    }

    // The block list sits over the link popover when both stand.
    if let Some(menu) = blocks {
        out.push(menu);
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

#[cfg(test)]
mod tests {
    use super::{fit_menu, place_menu};
    use crate::theme::{self, space};

    #[test]
    fn a_tall_menu_shrinks_into_the_room_on_the_roomier_side() {
        // Below fits the whole menu.
        assert_eq!(
            fit_menu(100., 100., 124., 200., 120., 1280., 720.),
            (100., 132., 120.)
        );
        // The foot leaves no room, so it flips above the caret line.
        assert_eq!(
            fit_menu(100., 600., 624., 200., 120., 1280., 720.),
            (100., 472., 120.)
        );
        // Neither side holds the whole menu: below is roomier, so it shrinks to that room.
        assert_eq!(
            fit_menu(100., 152., 176., 200., 400., 1280., 480.),
            (100., 184., 288.)
        );
        // Above is roomier here, so it flips and shrinks to the top bar.
        assert_eq!(
            fit_menu(100., 400., 424., 200., 400., 1280., 480.),
            (100., theme::TOPBAR + space::SM, 340.)
        );
    }

    #[test]
    fn a_menu_hangs_under_its_anchor_and_flips_above_the_foot() {
        assert_eq!(
            place_menu(100., 200., 60., 200., 120., 1280., 720.),
            (100., 200.)
        );
        assert_eq!(
            place_menu(100., 600., 420., 200., 120., 1280., 720.),
            (100., 420.)
        );
        assert_eq!(
            place_menu(0., 200., 60., 200., 120., 1280., 720.),
            (space::SM, 200.)
        );
        assert_eq!(
            place_menu(1200., 200., 60., 200., 120., 1280., 720.),
            (1072., 200.)
        );
        assert_eq!(
            place_menu(100., 600., 10., 200., 120., 1280., 720.),
            (100., theme::TOPBAR + space::SM)
        );
    }
}
