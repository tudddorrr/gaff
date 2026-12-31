use rune::{Cx, El, col, el, icon, row};
use rune_kit::Kit;
use rune_kit::shell::SidebarRow;

use crate::keys;
use crate::screen::{Mark, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};
use crate::ui::markdown::{self, Block};

use super::{MARK_COLUMNS, block_icon, icon_button, label, mark_meta, place_menu};

// The card a selection opens: where it turns the lines into another block, and the marks it can
// put on the words. Hovering the block row opens the list of blocks beside the card, and the card
// stands while the list does.
pub(super) fn selection_menu(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<(El, Option<El>)> {
    if s.menu_closed || !s.menu_ready {
        return None;
    }

    // A photo selection shows its own action row, not the formatting menu.
    if !s.chosen.is_empty()
        && s.chosen.iter().all(|piece| {
            s.blocks
                .iter()
                .any(|block| block.id == piece.block && block.kind == Block::Image)
        })
    {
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
    let anchor = boxes
        .first()
        .zip(boxes.last())
        .map(|(first, last)| (first[0], first[1], last[1] + last[3]));
    let placed = anchor.map(|(x, top, bottom)| {
        place_menu(
            x,
            bottom + space::SM,
            top - height - space::SM,
            width,
            height,
            across,
            down,
        )
    });
    // While the link prompt holds the keyboard, the selection boxes are gone and the menu stays
    // on the spot it was pinned to.
    let (x, y) = match placed {
        Some((x, y)) => {
            s.pin_menu(x, y);

            (x, y)
        }
        None => match s.menu_spot() {
            Some((pinned_x, pinned_y)) => (
                pinned_x.clamp(space::SM, (across - width - space::SM).max(space::SM)),
                pinned_y.clamp(
                    theme::TOPBAR + space::SM,
                    (down - height - space::SM).max(theme::TOPBAR + space::SM),
                ),
            ),
            None => return None,
        },
    };
    let menu = card(s, k, "selection-menu", x, y, false, anchor);
    let blocks = match s.menu_blocks {
        true => {
            let tall = menu_height(true);
            let beside = x + width + space::SM;
            let beside_left = match beside + width + space::SM > across {
                true => (x - width - space::SM).max(space::SM),
                false => beside,
            };
            // The list is tall, so its top stays inside the window while the card sits by the words.
            let floor = (down - tall - space::SM).max(theme::TOPBAR + space::SM);
            let below = y.clamp(theme::TOPBAR + space::SM, floor);

            Some(
                card(s, k, "block-menu", beside_left, below, true, None).on_hover_change(
                    |s: &mut Screen, inside: bool, _: &mut rune::Tx| {
                        s.set_menu_hover(None, Some(inside));
                    },
                ),
            )
        }
        false => None,
    };

    Some((menu, blocks))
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

fn card(
    s: &Screen,
    k: &Kit,
    key: &str,
    x: f32,
    y: f32,
    blocks: bool,
    anchor: Option<(f32, f32, f32)>,
) -> El {
    let width = theme::MENU;
    let height = menu_height(blocks);
    let listed = match blocks {
        true => {
            let near = s.photo_target_block();

            col()
                .key("menu-blocks")
                .w_full()
                .gap(theme::ROW_GAP)
                .children(markdown::BLOCKS.into_iter().map(|block| {
                    let current = s.selection_kind() == Some(block);
                    let near = near.clone();

                    block_row(k, block, current, move |s: &mut Screen| {
                        if s.linking.is_some() {
                            return;
                        }

                        s.menu_blocks = false;
                        s.menu_closed = true;

                        match block {
                            Block::Image => {
                                s.insert_empty_photo_near(near.as_deref());
                            }
                            _ => s.set_block(block),
                        }
                    })
                }))
        }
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
                    let meta = mark_meta(mark);
                    let named = words::text(meta.label).into_owned();
                    let keys = mark.chord().map(keys::keycaps).unwrap_or_default();
                    // A mark the selection carries stands in the accent, as Notion's does, so the
                    // menu says at a glance which marks shape the words.
                    let engaged = s.linking.is_some() && mark == Mark::Link;
                    let ink = match (s.marked(mark), engaged) {
                        (true, _) => k.c.text_accent,
                        (false, true) => k.c.icon_base,
                        (false, false) => k.c.icon_muted,
                    };
                    let fill = match engaged {
                        true => k.c.hover,
                        false => rune::Color::TRANSPARENT,
                    };
                    let mut button = icon_button(
                        k,
                        meta.key,
                        meta.icon,
                        named,
                        ink,
                        fill,
                        move |s: &mut Screen, tx: &mut rune::Tx| {
                            if s.linking.is_some() {
                                return;
                            }

                            match mark {
                                Mark::Link => {
                                    if s.start_link(anchor) {
                                        tx.instant();
                                    }
                                }
                                Mark::Clear => s.clear_formatting(),
                                _ => s.toggle_mark(mark),
                            }
                        },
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
pub(super) fn block_row(
    k: &Kit,
    block: Block,
    picked: bool,
    press: impl Fn(&mut Screen) + 'static,
) -> El {
    SidebarRow::new(words::text(label(block)).into_owned())
        .height(theme::ROW_HEIGHT)
        .icon(block_icon(block))
        .select_only()
        .selected(picked)
        .on_select(move |s: &mut Screen, _: &mut rune::Tx| press(s))
        .build(k)
        .key(format!("pick-{}", block.name()))
}

fn el_separator(k: &Kit) -> El {
    rune::el()
        .key("menu-rule")
        .w_full()
        .h(stroke::HAIRLINE)
        .fill(k.c.border_base)
}
