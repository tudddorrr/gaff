//! The two menus that stand over the document: the one a selection opens, and the one a typed
//! slash opens. Both are drawn at the place the pointer or the caret says.

use rune::{Cx, El, HelpKey, Key, KeyEvent, KeyPlatform, col, el, icon, row, text};
use rune_kit::shell::SidebarRow;
use rune_kit::{Button, ButtonVariant, Kit, TextInput};

use crate::icons as marks;
use crate::keys;
use crate::screen::{Mark, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};
use crate::ui::markdown::{self, Block};

// The formatting marks stand in a four-column grid, so their buttons keep one rhythm however
// many marks the menu holds.
const MARK_COLUMNS: usize = 4;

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

// The element key a mark's button carries.
fn mark_key(mark: Mark) -> &'static str {
    match mark {
        Mark::Bold => "mark-bold",
        Mark::Italic => "mark-italic",
        Mark::Underline => "mark-underline",
        Mark::Strike => "mark-strike",
        Mark::Code => "mark-code",
        Mark::Link => "mark-link",
        Mark::Clear => "mark-clear",
    }
}

// The keycaps the tooltip draws for a mark's chord, with the modifier glyphs Rune draws itself.
fn mark_keys(mark: Mark) -> Vec<HelpKey> {
    let Some(chord) = mark.chord() else {
        return Vec::new();
    };

    chord
        .keycaps_on(KeyPlatform::current())
        .into_iter()
        .map(|cap| match cap.as_str() {
            "⌘" => HelpKey::cmd(),
            "⇧" => HelpKey::shift(),
            "⌥" => HelpKey::option(),
            "⌃" => HelpKey::ctrl(),
            _ => HelpKey::text(cap),
        })
        .collect()
}

/// The menus and the placeholder, as layers over the window: each is placed from a window point
/// the field reports, so they stand in the window's own corner and not inside the pane.
pub fn overlays(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Vec<El> {
    let mut out = Vec::new();

    if let Some(names) = here(s, k, cx) {
        out.push(names);
    }

    let mut cards = selection_menu(s, k, cx);

    if let Some(cards) = cards.as_mut() {
        out.push(cards.remove(0));
    }

    if let Some(menu) = slash_menu(s, k, cx) {
        out.push(menu);
    }

    if let Some(prompt) = link_prompt(s, k, cx) {
        out.push(prompt);
    }

    if let Some(pop) = link_hover_pop(s, k, cx) {
        out.push(pop);
    }

    // The block list sits over the link popover when both stand.
    if let Some(cards) = cards {
        out.extend(cards);
    }

    if let Some(hint) = placeholder(s, k, cx) {
        out.push(hint);
    }

    out
}

// The names of everyone else in the room, an agent's name in the accent. They stand in the
// document's top padding, on the column's right edge, so they never push the title down and never
// scroll with the text.
fn here(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    if s.peers.is_empty() {
        return None;
    }

    let doc = cx.window_layout("doc")?;
    let names: Vec<El> = s
        .peers
        .iter()
        .map(|peer| {
            let ink = match peer.agent {
                true => k.c.text_accent,
                false => k.c.text_muted,
            };

            text(peer_name(peer))
                .font(k.ty.small)
                .color(ink)
                .max_lines(1)
        })
        .collect();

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

// The card a selection opens: where it turns the lines into another block, and the marks it can
// put on the words. Hovering the block row opens the list of blocks beside the card, and the card
// stands while the list does.
fn selection_menu(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<Vec<El>> {
    if s.menu_closed || !s.menu_ready {
        return None;
    }

    // A selection across blocks belongs to the read texts, and its boxes come from the group.
    // The field's boxes answer while the keyboard holds a selection inside one block. An undone
    // selection the runtime cannot hold paints from its marks, so its boxes come from the read
    // texts the selection covers.
    let mut boxes = match s.focused_key() {
        Some(key) if s.chosen.is_empty() => cx.field_selection_rects(&key),
        _ => cx.selection_rects(),
    };

    if boxes.is_empty() && !s.restored_marks().is_empty() {
        for piece in &s.chosen {
            if let Some(rect) = cx.window_layout(&format!("read-{}", piece.block)) {
                boxes.push(rect);
            }
        }

        boxes.sort_by(|one, other| one[1].total_cmp(&other[1]));
    }
    let (across, down) = cx.window_size();
    let height = menu_height(false);
    let width = theme::MENU;
    let placed = boxes.first().zip(boxes.last()).map(|(first, last)| {
        let x = (first[0] + (last[0] + last[2]) / 2.0 - width / 2.0)
            .clamp(space::SM, across - width - space::SM);
        // A selection at the head of the window has no room above it, so the card hangs under
        // it.
        let above = first[1] - height - space::SM;
        let y = match above < theme::TOPBAR {
            true => last[1] + last[3] + space::SM,
            false => above,
        };

        (x, y)
    });
    let (x, y) = match s.menu_spot() {
        Some((pinned_x, pinned_y)) => match placed {
            Some((_, fresh_y)) => {
                s.pin_menu(pinned_x, fresh_y);

                (
                    pinned_x.clamp(space::SM, across - width - space::SM),
                    fresh_y,
                )
            }
            // While the link prompt holds the keyboard, the selection boxes are gone and the
            // menu stays on the spot it was pinned to.
            None => (
                pinned_x.clamp(space::SM, (across - width - space::SM).max(space::SM)),
                pinned_y.clamp(
                    theme::TOPBAR + space::SM,
                    (down - height - space::SM).max(theme::TOPBAR + space::SM),
                ),
            ),
        },
        None => {
            let (pinned_x, pinned_y) = placed?;

            s.pin_menu(pinned_x, pinned_y);

            (pinned_x, pinned_y)
        }
    };
    let mut cards = vec![card(s, k, "selection-menu", x, y, false)];

    if s.menu_blocks {
        let tall = menu_height(true);
        let beside = x + width + space::SM;
        let beside_left = match beside + width + space::SM > across {
            true => (x - width - space::SM).max(space::SM),
            false => beside,
        };
        // The list is tall, so its top stays inside the window while the card sits by the words.
        let floor = (down - tall - space::SM).max(theme::TOPBAR + space::SM);
        let below = y.clamp(theme::TOPBAR + space::SM, floor);

        cards.push(
            card(s, k, "block-menu", beside_left, below, true).on_hover_change(
                |s: &mut Screen, inside: bool, _: &mut rune::Tx| {
                    s.set_menu_hover(None, Some(inside));
                },
            ),
        );
    }

    Some(cards)
}

// The address box the Link mark opens for the words the selection covers.
fn link_prompt(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    let linking = s.linking.as_ref()?;
    let (across, down) = cx.window_size();
    let width = theme::DIALOG;
    let height = space::LG * 2.0 + theme::ROW_HEIGHT + space::MD + space::XXL;
    let anchor = linking.anchor.unwrap_or((
        (across - width) / 2.0 + width / 2.0,
        theme::TOPBAR + space::XXXL,
    ));
    // The popover's left edge lines up with the Link button's own left edge, padding and all,
    // so it reads as growing out of the button that opened it. Editing a hovered link takes the
    // place its link card had instead.
    let lined_up = match linking.from_hover {
        Some(rect) if rect[0] + width + space::SM > across => {
            (across - width - space::SM).max(space::SM)
        }
        Some(rect) => rect[0],
        None => match match (s.menu_ready, s.menu_closed) {
            (true, false) => s.menu_spot(),
            _ => None,
        } {
            Some((menu_x, _)) => {
                let content = theme::MENU - 2.0 * space::MD;
                let cell =
                    (content - (MARK_COLUMNS as f32 - 1.0) * space::SM) / MARK_COLUMNS as f32;
                let column = Mark::ALL
                    .iter()
                    .position(|mark| *mark == Mark::Link)
                    .unwrap_or(0)
                    % MARK_COLUMNS;

                menu_x
                    + space::MD
                    + column as f32 * (cell + space::SM)
                    + (cell - theme::ROW_HEIGHT) / 2.0
            }
            None => anchor.0 - width / 2.0,
        },
    };
    let x = lined_up.clamp(space::SM, (across - width - space::SM).max(space::SM));
    let below = match linking.from_hover {
        Some(rect) => rect[1] + rect[3] + space::XS,
        None => anchor.1 + theme::ROW_HEIGHT / 2.0 + space::XS,
    };
    let y = match below + height + space::SM > down {
        true => match linking.from_hover {
            Some(rect) => (rect[1] - height - space::XS).max(theme::TOPBAR + space::SM),
            None => (anchor.1 - theme::ROW_HEIGHT / 2.0 - space::XS - height)
                .max(theme::TOPBAR + space::SM),
        },
        false => below,
    };
    let input = TextInput::new(&linking.url)
        .label(words::text(Message::Link).into_owned())
        .placeholder(words::text(Message::LinkPrompt).into_owned())
        .width(None)
        .height(theme::ROW_HEIGHT)
        .on_edit(|s: &mut Screen| &mut s.linking.as_mut().expect("the link prompt is open").url)
        .on_submit(|s: &mut Screen, tx: &mut rune::Tx| {
            s.apply_link();
            tx.instant();
        })
        .on_key(|s: &mut Screen, event: &KeyEvent, _: &mut rune::Tx| {
            if event.key == Key::Escape {
                s.cancel_link();

                return true;
            }

            false
        })
        .build(k)
        .key("link-url")
        .no_focus_ring();
    let cancel = Button::new(words::text(Message::Cancel).into_owned())
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut Screen| s.cancel_link())
        .build(k)
        .key("link-cancel");
    let apply = Button::new(words::text(Message::Apply).into_owned())
        .on_press(|s: &mut Screen| s.apply_link())
        .build(k)
        .key("link-apply");

    Some(
        col()
            .key("link-menu")
            .absolute(x, y)
            .w(width)
            .radius(k.radius.md)
            .border(stroke::HAIRLINE, k.c.border_base)
            .fill(k.c.bg_base)
            .padding(space::LG)
            .gap(space::MD)
            .transition(rune::Transition::none())
            .child(input)
            .child(
                row()
                    .key("link-actions")
                    .w_full()
                    .gap(space::SM)
                    .justify_end()
                    .children([cancel, apply]),
            ),
    )
}

// One icon button on the link card: a transparent square that lights under the pointer.
fn link_action(
    k: &Kit,
    key: &str,
    glyph: &'static rune::Icon,
    name: Message,
    press: impl Fn(&mut Screen, &mut rune::Tx) + 'static,
) -> El {
    let named = words::text(name.clone()).into_owned();

    row()
        .key(key)
        .role("button")
        .label(named.clone())
        .help(named)
        .size(theme::ROW_HEIGHT, theme::ROW_HEIGHT)
        .center()
        .radius(k.radius.md)
        .focusable(false)
        .cursor(rune::Cursor::Pointer)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(k.c.hover)
        .press_fill(k.c.pressed)
        .on_press(press)
        .child(icon(glyph, theme::font::MD).color(k.c.icon_muted))
}

// The small card a hovered link opens under its words: its address, a copy button, and icons to
// edit or delete the link.
fn link_hover_pop(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    if s.linking.is_some() {
        return None;
    }

    let hover = s.link_hover.as_ref()?;
    let (across, down) = cx.window_size();
    let max = theme::DIALOG;
    let height = space::XXXL;
    let x = match hover.rect[0] + max + space::SM > across {
        true => (across - max - space::SM).max(space::SM),
        false => hover.rect[0],
    };
    let below = hover.rect[1] + hover.rect[3] + space::XS;
    let y = match below + height + space::SM > down {
        true => (hover.rect[1] - height - space::XS).max(theme::TOPBAR + space::SM),
        false => below,
    };
    let copy = link_action(
        k,
        "link-copy",
        &marks::COPY,
        Message::CopyLink,
        |s: &mut Screen, tx: &mut rune::Tx| {
            if let Some(link) = &s.link_hover {
                tx.copy(link.url.clone());
            }
        },
    );
    let edit = link_action(
        k,
        "link-edit",
        &marks::PENCIL,
        Message::Edit,
        |s: &mut Screen, tx: &mut rune::Tx| {
            let anchor = tx.press_point().map(|p| (p.window_x, p.window_y));

            if s.edit_hovered_link(anchor) {
                tx.instant();
            }
        },
    );
    let delete = link_action(
        k,
        "link-delete",
        &marks::TRASH,
        Message::Delete,
        |s: &mut Screen, tx: &mut rune::Tx| {
            if s.delete_hovered_link() {
                tx.instant();
            }
        },
    );

    Some(
        row()
            .key("link-hover")
            .absolute(x, y)
            .h(height)
            .max_w(max)
            .pl(space::MD)
            .pr(space::XS)
            .gap(space::SM)
            .items_center()
            .radius(k.radius.md)
            .border(stroke::HAIRLINE, k.c.border_base)
            .fill(k.c.layer_01)
            .keeps_text_selection()
            .on_hover_change(|s: &mut Screen, inside: bool, _: &mut rune::Tx| {
                s.set_link_pop_hover(inside);
            })
            .child(
                col().key("link-hover-text").min_w(0.0).shrink().child(
                    text(hover.url.clone())
                        .font(k.ty.ui)
                        .color(k.c.text_base)
                        .truncate()
                        .max_lines(1),
                ),
            )
            .child(
                row()
                    .key("link-hover-actions")
                    .gap(space::XXS)
                    .items_center()
                    .children([copy, edit, delete]),
            ),
    )
}

// The list a typed slash opens, under the line the caret stands on.
fn slash_menu(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    s.slash.as_ref()?;

    let query = s.slash_query();
    let slash = s.slash.as_ref()?;
    let at = cx.caret(&Screen::block_key(&slash.block))?;
    let (across, down) = cx.window_size();
    let found = hits(query);
    let rows = found.len().max(1) as f32;
    let height = rows * (theme::ROW_HEIGHT + theme::ROW_GAP) + space::SM * 2.0;
    let width = theme::MENU;
    let x = at[0].clamp(space::SM, (across - width - space::SM).max(space::SM));
    let y = match at[1] + at[3] + space::SM + height > down {
        true => (at[1] - height - space::SM).max(theme::TOPBAR),
        false => at[1] + at[3] + space::SM,
    };
    let listed = match found.is_empty() {
        true => row()
            .key("slash-none")
            .h(theme::ROW_HEIGHT)
            .px(space::SM)
            .items_center()
            .child(
                text(words::text(Message::NoBlock).into_owned())
                    .font(k.ty.ui)
                    .color(k.c.text_faint),
            ),
        false => {
            let current = s.slash.as_ref().map_or(0, |slash| slash.pick);

            col()
                .key("slash-rows")
                .w_full()
                .gap(theme::ROW_GAP)
                .children(found.into_iter().enumerate().map(|(index, block)| {
                    block_row(k, block, index == current, move |s: &mut Screen| {
                        s.slash_take(block)
                    })
                }))
        }
    };

    Some(
        col()
            .key("slash-menu")
            .absolute(x, y)
            .w(width)
            .h(height)
            .radius(k.radius.md)
            .border(stroke::HAIRLINE, k.c.border_base)
            .fill(k.c.bg_base)
            .padding(space::SM)
            // A press in the menu leaves the keyboard in the document, so the slash and its query
            // stand while the row is pressed.
            .preserve_focus_on_press(true)
            .child(listed),
    )
}

// The block a line holds while it has no words yet, drawn in the faint ink at the block's own size.
fn placeholder(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    let focused = s.focused()?;

    if focused.edit.anchor != focused.edit.focus || !focused.edit.focused {
        return None;
    }

    let block = s.empty_block()?;
    let at = cx.caret(&s.focused_key()?)?;
    // The name draws at the size the block's words will take, so the line it names is the line
    // that is coming.
    // The name draws in the line height the field gives that size, so its box is the caret's box.
    let size = match block {
        Block::Heading(level) => markdown::heading_size(level),
        _ => crate::theme::font::SM,
    };
    let style = rune::TextStyle {
        size,
        weight: match block {
            Block::Heading(_) => 600.0,
            _ => k.ty.ui.weight,
        },
        line_height: size * crate::theme::LINE,
        ..k.ty.ui
    };

    Some(
        text(words::text(label(block)).into_owned())
            .absolute(at[0], at[1])
            .font(style)
            .color(k.c.text_faint)
            .max_lines(1),
    )
}

// The rows the formatting marks take in their four-column grid, with the air between them.
fn mark_grid_height() -> f32 {
    let rows = Mark::ALL.len().div_ceil(MARK_COLUMNS) as f32;

    rows * theme::ROW_HEIGHT + (rows - 1.0) * space::SM
}

// The height a menu takes, so a card wraps what it holds and a menu placed above a selection or
// a caret leaves room for all of it.
fn menu_height(blocks: bool) -> f32 {
    match blocks {
        true => {
            let rows = markdown::BLOCKS.len() as f32;

            rows * theme::ROW_HEIGHT + (rows - 1.0) * theme::ROW_GAP + space::MD * 2.0
        }
        false => {
            theme::ROW_HEIGHT
                + space::SM
                + stroke::HAIRLINE
                + space::SM
                + mark_grid_height()
                + space::MD * 2.0
        }
    }
}

fn card(s: &Screen, k: &Kit, key: &str, x: f32, y: f32, blocks: bool) -> El {
    let width = theme::MENU;
    let height = menu_height(blocks);
    let listed = match blocks {
        true => col()
            .key("menu-blocks")
            .w_full()
            .gap(theme::ROW_GAP)
            .children(markdown::BLOCKS.into_iter().map(|block| {
                let current = s.selection_kind() == Some(block);

                block_row(k, block, current, move |s: &mut Screen| {
                    if s.linking.is_some() {
                        return;
                    }

                    s.menu_blocks = false;
                    s.menu_closed = true;
                    s.set_block(block);
                })
            })),
        false => {
            // Blocks of one kind go by their name. A selection across kinds says so, and carries
            // the first block's mark as Notion's does.
            let kind = s.selection_kind();
            let lead = kind.unwrap_or_else(|| s.selection_lead());
            let named = match kind {
                Some(kind) => words::text(label(kind)).into_owned(),
                None => words::text(Message::MultipleTypes).into_owned(),
            };
            let chevron = row()
                .key("turn-chevron")
                .size(theme::font::MD, theme::font::MD)
                .child(
                    icon(&rune_kit::glyphs::CHEVRON_RIGHT, theme::font::MD).color(k.c.icon_muted),
                );
            let head = SidebarRow::new(named)
                .height(theme::ROW_HEIGHT)
                .icon(block_icon(lead))
                .trailing(chevron)
                .select_only()
                .on_select(|s: &mut Screen, _: &mut rune::Tx| {
                    if s.linking.is_none() {
                        s.set_menu_hover(Some(true), None);
                    }
                })
                .build(k)
                .key("menu-turn")
                // A pointer resting on the row opens the list of blocks beside the card.
                .on_hover_change(|s: &mut Screen, inside: bool, _: &mut rune::Tx| {
                    if s.linking.is_none() {
                        s.set_menu_hover(Some(inside), None);
                    }
                });

            let marks: Vec<El> = Mark::ALL
                .into_iter()
                .map(|mark| {
                    let named = words::text(mark_label(mark)).into_owned();
                    let keys = mark_keys(mark);
                    // A mark the selection carries stands in the accent, as Notion's does, so the
                    // menu says at a glance which marks shape the words.
                    let engaged = s.linking.is_some() && mark == Mark::Link;
                    let ink = match (s.marked(mark), engaged) {
                        (true, _) => k.c.text_accent,
                        (false, true) => k.c.icon_base,
                        (false, false) => k.c.icon_muted,
                    };
                    let mut button = row()
                        .key(mark_key(mark))
                        .role("button")
                        .label(named.clone())
                        .help(named)
                        .size(theme::ROW_HEIGHT, theme::ROW_HEIGHT)
                        .center()
                        .radius(k.radius.md)
                        .cursor(rune::Cursor::Pointer)
                        // A press in the menu leaves the keyboard in the document, so the
                        // selection and the words that follow it stay put.
                        .focusable(false)
                        .fill(match engaged {
                            true => k.c.hover,
                            false => rune::Color::TRANSPARENT,
                        })
                        .hover_fill(k.c.hover)
                        .press_fill(k.c.pressed)
                        .on_press(move |s: &mut Screen, tx: &mut rune::Tx| {
                            if s.linking.is_some() {
                                return;
                            }

                            match mark {
                                Mark::Link => {
                                    let anchor = tx.press_point().map(|p| (p.window_x, p.window_y));

                                    if s.start_link(anchor) {
                                        tx.instant();
                                    }
                                }
                                Mark::Clear => s.clear_formatting(),
                                _ => s.toggle_mark(mark),
                            }
                        })
                        .child(
                            icon(mark_icon(mark), theme::font::MD)
                                .color(ink)
                                .a11y_hidden(),
                        );

                    if !keys.is_empty() {
                        button = button.help_keys(keys);
                    }

                    button
                })
                .collect();

            col()
                .key("menu-marks")
                .w_full()
                .gap(space::SM)
                // The block row sits on the marks' inset, so its mark and hover fill line up with
                // the grid below it.
                .child(
                    col()
                        .key("menu-turn-row")
                        .w_full()
                        .px(space::XS)
                        .child(head),
                )
                .child(el_separator(k))
                .child(
                    el().key("mark-grid")
                        .w_full()
                        .equal_columns(MARK_COLUMNS)
                        .justify_items(rune::JustifyItems::Center)
                        .items_center()
                        .gap(space::SM)
                        .children(marks),
                )
        }
    };

    col()
        .key(key)
        .absolute(x, y)
        .w(width)
        .h(height)
        .radius(k.radius.md)
        .border(stroke::HAIRLINE, k.c.border_base)
        .fill(k.c.bg_base)
        .padding(space::MD)
        // A press in the menu leaves the keyboard and the selection in the document, so the menu
        // stands while a mark or a block lands and the words stay taken.
        .keeps_text_selection()
        .child(listed)
}

// One block in a menu: the kit's own row, so the label stands on the same left guide as the tree's
// and the pick takes the selected fill. The row never takes the keyboard, so the field behind it
// keeps the slash or the selection it stands on.
fn block_row(k: &Kit, block: Block, picked: bool, press: impl Fn(&mut Screen) + 'static) -> El {
    SidebarRow::new(words::text(label(block)).into_owned())
        .height(theme::ROW_HEIGHT)
        .icon(block_icon(block))
        .select_only()
        .selected(picked)
        .on_select(move |s: &mut Screen, _: &mut rune::Tx| press(s))
        .build(k)
        .key(format!("pick-{}", block.key()))
}

fn el_separator(k: &Kit) -> El {
    rune::el()
        .key("menu-rule")
        .w_full()
        .h(stroke::HAIRLINE)
        .fill(k.c.border_base)
}

/// The keys a block's field takes before the field sees them: the slash menu's keys, a split at
/// Enter, joining at Backspace at a block's head, and movement between blocks at their edges.
/// Answers whether the key was consumed.
pub fn on_key(s: &mut Screen, event: &KeyEvent, tx: &mut rune::Tx, id: &str) -> bool {
    if keys::undo(event) {
        if s.undo_document(tx) {
            tx.instant();
        }

        return true;
    }

    if keys::redo(event) {
        if s.redo_document(tx) {
            tx.instant();
        }

        return true;
    }

    if event.is_command('a')
        && s.slash.is_none()
        && let Some(block) = s.focused()
        && block.id == id
    {
        let len = block.edit.text.len();
        let (from, to) = (
            block.edit.anchor.min(block.edit.focus),
            block.edit.anchor.max(block.edit.focus),
        );
        let whole = from == 0 && to == len;

        if let Some(list) = s.list_key(id)
            && !(whole && s.list_single(id))
        {
            tx.select_all_text(list);

            return true;
        }

        if whole {
            tx.select_all_text("blocks");

            return true;
        }
    }

    if s.slash.as_ref().is_some_and(|slash| slash.block == id) {
        match event.key {
            Key::Down => {
                s.slash_step(1);

                return true;
            }
            Key::Up => {
                s.slash_step(-1);

                return true;
            }
            Key::Enter => {
                s.slash_pick();

                return true;
            }
            Key::Escape => {
                s.slash = None;

                return true;
            }
            _ => {}
        }
    }

    if let Key::Text(typed) = &event.key
        && typed == "/"
        && s.slash_opens(id)
    {
        s.open_slash(id);
    }

    if event.key == Key::Backspace {
        if s.drop_empty_block() {
            return true;
        }

        if s.backspace_at_start(id) {
            tx.instant();

            return true;
        }

        return false;
    }

    // Enter splits the block. Inside code it stays a plain newline, and with shift held it does
    // too, so a block can hold its own lines.
    if event.key == Key::Enter && !event.mods.shift && !s.in_code_block() {
        s.split_block(id);
        // The block under the caret swaps to a field at once, without fading in.
        tx.instant();

        return true;
    }

    if event.key == Key::Up && s.caret_first_line(id) {
        let moved = s.move_focus(id, -1);

        if moved {
            tx.instant();
        }

        return moved;
    }

    if event.key == Key::Down && s.caret_last_line(id) {
        let moved = s.move_focus(id, 1);

        if moved {
            tx.instant();
        }

        return moved;
    }

    false
}
