use rune::{Cx, El, ScrollSpec, TextStyle, Transition, Tx, col, el, row, text};
use rune_kit::{Button, ControlSize, Kit, TextArea, TextInput};

use crate::icons as marks;
use crate::screen::{Chosen, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, font, space, stroke};
use crate::ui::blocks;
use crate::ui::markdown;

use super::editor_copy;
use super::editor_read::{copy_breaks, read, select_embed};

// Takes an image, a URL or a paste over a selection that spans blocks where no field holds the keyboard.
pub(super) fn root_paste(el: El) -> El {
    el.on_paste_content(
        |s: &mut Screen, content: &rune::ClipboardContent, tx: &mut Tx| {
            if let Some(image) = content.image() {
                let target = s.photo_paste_target();

                s.paste_photo(image.png().to_vec(), target.as_deref(), tx);

                return;
            }

            if s.paste_link_selection(content.text()) || s.paste_blocks(content.text(), tx) {
                tx.instant();
            }
        },
    )
}

pub fn pane(s: &Screen, k: &Kit, cx: &mut Cx<Screen>, bar_min: f32) -> El {
    // The pane shares the row with the tree and the chat, so it takes what they leave.
    let Some(_) = s.open else {
        return empty(s, k);
    };

    if !s.restored_marks().is_empty() {
        cx.mark_texts(s.restored_marks().iter().cloned());
    }

    let numbers = super::editor_lists::numbers(&s.blocks);
    let copy_source = editor_copy::copy_source(editor_copy::snapshot(&s.blocks));

    let mut views: Vec<El> = Vec::with_capacity(s.blocks.len());
    let mut starts: Vec<usize> = Vec::with_capacity(s.blocks.len());
    let mut index = 0;

    while index < s.blocks.len() {
        if s.blocks[index].kind.is_list() {
            let run_start = index;
            let mut groups = Vec::new();

            while index < s.blocks.len() && s.blocks[index].kind.is_list() {
                let depth = s.blocks[index].depth;
                let Some(family) = s.blocks[index].kind.list_family() else {
                    break;
                };

                groups.push(super::editor_lists::group(
                    s, k, &numbers, &mut index, depth, family,
                ));
            }

            starts.push(run_start);
            views.push(
                col()
                    .key(format!("lists-{}", s.blocks[run_start].id))
                    .w_full()
                    .gap(space::LG)
                    .pt(match run_start == 0 {
                        true => 0.0,
                        false => theme::block::LIST_BEFORE,
                    })
                    .pb(theme::block::LIST_AFTER)
                    .children(groups),
            );

            continue;
        }

        starts.push(index);
        views.push(block_view(s, k, index, numbers[index]));
        index += 1;
    }

    let shown = super::photos::slots(s, k, views, starts);

    // A readable column, 32 either side, so the text never runs the window's whole width.
    let trailing_table = s
        .blocks
        .last()
        .is_some_and(|block| block.kind == markdown::Block::Table);
    let doc_scroll = col()
        .key("doc-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    let doc_scroll = doc_scroll
        .on_drop_files(|s: &mut Screen, files, tx| s.drop_photo_files(files, None, tx))
        .on_drop_hover(|s: &mut Screen, over, _| match over {
            true => s.set_photo_drop_end(),
            false => s.photo_drop_clear(),
        })
        .on_drop_move(|s: &mut Screen, _, _| s.set_photo_drop_end());
    let doc_scroll = match trailing_table {
        true => {
            doc_scroll.on_background_press(|s: &mut Screen, tx: &mut Tx| s.press_under_table(tx))
        }
        false => doc_scroll,
    };
    let pane_height = (cx.window_size().1 - theme::TOPBAR).max(theme::OVERSCROLL);
    let bottom = match s.match_space {
        true => pane_height,
        false => theme::OVERSCROLL,
    };
    let doc = col()
        .key("doc")
        .w_full()
        .max_w(theme::DOC)
        .grow(1.0)
        .min_h(0.0)
        // The document grows past the window, so the pane scrolls it and the caret follows.
        .child(
            doc_scroll.child(
                col()
                    .key("doc-text")
                    .w_full()
                    .pt(space::XXXL)
                    .pb(bottom)
                    .px(space::XXXL)
                    .gap(theme::block::TEXT_AFTER + theme::block::HEADING_BEFORE)
                    .child(title(s, k))
                    .child(
                        col()
                            .key("blocks")
                            .w_full()
                            .selection_group(true)
                            .selection_copy(copy_source)
                            .on_selection_change(selection_changed)
                            .children(shown),
                    ),
            ),
        );

    let mut pane = row()
        .key("pane")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .fill(k.c.page)
        .justify_center()
        .child(doc);
    if !s.restored_marks().is_empty() {
        pane = pane.on_press(|s: &mut Screen, _: &mut Tx| s.clear_selection());
    }
    if s.find_open {
        pane = pane.child(super::find::bar(s, k));
    }

    // The agent's bar floats over the foot of the middle column, so the page never shifts when
    // a run starts or stops.
    if let Some((name, step, rise)) = s.agent_bar() {
        pane = pane.child(agent_bar(
            k,
            BarView {
                name,
                step,
                prev: s.agent_status_prev(),
                dots: s.status_dots,
                roll: s.status_roll,
                provider: s.agent_provider(),
                rise,
                min: bar_min,
            },
        ));
    }

    pane
}

// The floating bar at the foot of the document while an agent is present: who is here, and
// what it is doing. Pinned over the page so it never pushes the text down.
struct BarView {
    name: String,
    step: Message,
    prev: Option<Message>,
    dots: usize,
    roll: f32,
    provider: String,
    rise: f32,
    min: f32,
}

fn agent_bar(k: &Kit, bar: BarView) -> El {
    let BarView {
        name,
        step,
        prev,
        dots,
        roll,
        provider,
        rise,
        min,
    } = bar;
    let slide = space::XXXXL + space::LG;
    let bottom = space::LG - (1.0 - rise) * slide;

    row()
        .key("agent-bar-wrap")
        .pin(Some(0.0), None, Some(0.0), Some(bottom))
        .justify_center()
        .child(
            row()
                .key("agent-bar")
                .h(space::XXXXL)
                .px(space::LG)
                .gap(space::MD)
                .items_center()
                .min_w(min)
                .radius(k.radius.sm)
                .border(stroke::HAIRLINE, k.c.border_base)
                .fill(k.c.bg_base)
                .child(
                    rune::icon(marks::provider(&provider), theme::font::MD).color(k.c.text_muted),
                )
                .child(text(name).font(k.ty.ui_medium).color(k.c.text_accent))
                .child({
                    let (shown, dy, alpha) = match &prev {
                        None => (step, 0.0, 1.0),
                        Some(old) if roll < 0.5 => {
                            let t = roll * 2.0;
                            (old.clone(), -t * space::SM, 1.0 - t)
                        }
                        Some(_) => {
                            let t = (roll - 0.5) * 2.0;
                            (step, (1.0 - t) * space::SM, t)
                        }
                    };

                    row()
                        .key("agent-bar-step")
                        .h(space::XL)
                        .items_center()
                        .shrink()
                        .min_w(0.0)
                        .child(
                            row()
                                .h(space::XL)
                                .items_center()
                                .mt(dy)
                                .opacity(alpha)
                                .child(
                                    text(words::text(shown).into_owned())
                                        .font(k.ty.ui_medium)
                                        .color(k.c.text_base)
                                        .max_lines(1)
                                        .truncate()
                                        .shrink()
                                        .min_w(0.0),
                                ),
                        )
                        .child(
                            text(".".repeat(dots))
                                .font(k.ty.ui_medium)
                                .color(k.c.text_base)
                                .max_lines(1),
                        )
                }),
        )
}

// A selection that stays inside the edited block's read text becomes that block's field
// selection. One that takes in another block belongs to the document, and each block's stretch
// of it is kept so the menus can shape and mark every block it touches.
fn selection_changed(s: &mut Screen, change: &rune::SelectionChange, tx: &mut Tx) {
    let dragging = change.dragging();

    s.selection_dragged(dragging);

    let Some(selection) = change.selection() else {
        // The link prompt keeps the formatting menu's selection snapshot until it closes, and
        // the one clear left over from its focus does not drop it either.
        if s.linking.is_none() && !s.take_link_hold() && !std::mem::take(&mut s.selection_hold) {
            s.chosen.clear();
            s.selection_marks.clear();
            s.selection_text.clear();
            s.restored_marks.clear();
            s.restored_text.clear();
        }

        return;
    };
    s.selection_hold = false;
    let k = theme::kit(true);
    let mut chosen = Vec::new();

    for text in selection.texts() {
        let range = text.range();

        if range.is_empty() {
            continue;
        }

        if let Some((cell_block, row, col)) = text
            .key()
            .and_then(crate::screen::tables::parse_cell_read_key)
            && let Some(block) = s
                .blocks
                .iter()
                .find(|block| block.id == cell_block && block.kind == markdown::Block::Table)
        {
            let layout = markdown::parse_layout(&block.edit.text);

            if let Some(cell_range) = layout.cell_range(row, col) {
                let cell = layout
                    .table
                    .rows
                    .get(row)
                    .and_then(|row| row.get(col))
                    .cloned()
                    .unwrap_or_default();
                let read = markdown::block_read(markdown::Block::Text, &cell, &k);
                let from = cell_range.start
                    + markdown::table::cell_offset_to_raw(
                        &cell,
                        read.raw_at(&cell, range.start).min(cell.len()),
                    );
                let to = cell_range.start
                    + markdown::table::cell_offset_to_raw(
                        &cell,
                        read.raw_end(&cell, range.end).min(cell.len()),
                    );

                if from < to {
                    chosen.push(Chosen {
                        block: cell_block,
                        from,
                        to,
                    });
                }
            }

            continue;
        }

        let Some(id) = text.key().and_then(|key| key.strip_prefix("read-")) else {
            continue;
        };

        let Some(block) = s.blocks.iter().find(|block| block.id == id) else {
            continue;
        };

        let read = markdown::block_read(block.kind, &block.edit.text, &k);
        let (from, to) = (
            read.raw_at(&block.edit.text, range.start),
            read.raw_end(&block.edit.text, range.end),
        );

        chosen.push(Chosen {
            block: id.to_string(),
            from,
            to,
        });
    }

    s.selected_photo = match chosen.as_slice() {
        [piece] => s
            .blocks
            .iter()
            .any(|block| block.id == piece.block && block.kind == markdown::Block::Image)
            .then(|| piece.block.clone()),
        _ => None,
    };
    s.chosen = chosen;
    s.selection_marks = selection.texts().iter().map(|text| text.mark()).collect();
    s.selection_text = selection.text().to_string();
    s.restored_marks.clear();
    s.restored_text.clear();

    if dragging {
        return;
    }

    let Some(focused) = s.focused_block.clone() else {
        return;
    };
    let texts = selection.texts();
    let table_cell = s
        .table_edit
        .as_ref()
        .filter(|edit| edit.block == focused)
        .map(|edit| (edit.row, edit.col));

    if let Some((row, col)) = table_cell {
        let expected = crate::screen::tables::cell_read_key(&focused, row, col);

        if texts.len() == 1 && texts[0].key() == Some(expected.as_str()) {
            let range = texts[0].range();

            if let Some(block) = s.blocks.iter().find(|block| block.id == focused) {
                let layout = markdown::parse_layout(&block.edit.text);
                let cell = layout
                    .table
                    .rows
                    .get(row)
                    .and_then(|row| row.get(col))
                    .cloned()
                    .unwrap_or_default();
                let read = markdown::block_read(markdown::Block::Text, &cell, &k);
                let (a, b) = (
                    read.raw_at(&cell, range.start).min(cell.len()),
                    read.raw_end(&cell, range.end).min(cell.len()),
                );

                if let Some(edit) = s.table_edit.as_mut() {
                    edit.edit.set_selection(a, b);
                }
            }

            s.chosen.clear();
            tx.clear_text_selection();
            tx.instant();

            return;
        }
    }

    let key = format!("read-{focused}");
    let editable = s
        .blocks
        .iter()
        .find(|block| block.id == focused)
        .is_some_and(|block| {
            !matches!(
                block.kind,
                markdown::Block::Image | markdown::Block::Video | markdown::Block::Table
            )
        });

    if editable && texts.len() == 1 && texts[0].key() == Some(key.as_str()) {
        if let Some(block) = s.blocks.iter_mut().find(|block| block.id == focused) {
            let range = texts[0].range();
            let read = markdown::block_read(block.kind, &block.edit.text, &k);
            let (a, b) = (
                read.raw_at(&block.edit.text, range.start),
                read.raw_end(&block.edit.text, range.end),
            );

            block.edit.set_selection(a, b);
        }

        s.chosen.clear();
        tx.clear_text_selection();
        tx.instant();

        return;
    }

    // A selection that takes in another block or another text takes the keyboard off the field,
    // so the copy chord answers the document's selection instead of the field's.
    tx.blur();
    tx.instant();
}

// One block with its own air: a heading stands off the block above it, a list item carries its
// mark in a column of its own, a quote its bar, and code its band. A table draws as a grid of
// cells; an image and a video are drawn whole.
pub(super) fn block_view(s: &Screen, k: &Kit, index: usize, numbered: usize) -> El {
    let block = &s.blocks[index];
    let id = block.id.clone();
    let agent = s.agent_marks_block(index);
    let locked = s.block_locked(index);
    let peer = s
        .peers
        .iter()
        .find(|peer| !peer.agent && peer.block == Some(index));
    let drawn = markdown::block_draw_code_language(
        block.kind,
        &block.edit.text,
        k,
        block.code_language.as_deref(),
    );
    let field_key = Screen::block_key(&id);
    let embedded = !block.kind.has_field();
    let focused = !embedded && s.focused_block.as_ref() == Some(&id);

    let field = || {
        TextArea::new(&block.edit)
            .plain()
            .read_only(locked)
            .label(words::text(Message::Document).into_owned())
            .width(None)
            .auto_grow(1, 10000)
            // A block under the window comes into view when the keyboard lands in it, so a split
            // at the foot of the page carries the pane down.
            .reveal_caret_on_focus(true)
            .return_inserts_newline(true)
            .spans(drawn.spans.clone())
            .conceal(drawn.hidden.clone())
            .replace_ranges(drawn.shown.clone())
            .line_layouts(drawn.line_layouts.clone())
            .line_fills(drawn.line_fills.clone())
            .on_edit({
                let id = id.clone();

                move |s: &mut Screen| s.edit_mut(&id)
            })
            .on_input_paste({
                let id = id.clone();

                move |s: &mut Screen, content: &rune::ClipboardContent, tx: &mut rune::Tx| {
                    if let Some(image) = content.image() {
                        s.paste_photo(image.png().to_vec(), Some(&id), tx);

                        return true;
                    }

                    s.paste_link_block(&id, content.text()) || s.paste_blocks(content.text(), tx)
                }
            })
            .on_input_copy({
                let id = id.clone();

                move |s: &mut Screen, _: bool, _: &mut rune::Tx| editor_copy::field_copy(s, &id)
            })
            .on_key_preview({
                let id = id.clone();

                move |s: &mut Screen, event: &rune::KeyEvent, tx: &mut rune::Tx| {
                    blocks::on_key(s, event, tx, &id)
                }
            })
            .build(k)
            .key(field_key.clone())
            // The field and the read text swap places under the keyboard. Neither fades in.
            .transition(Transition::none())
            .no_focus_ring()
    };

    let body = {
        if block.kind == markdown::Block::Table {
            super::editor_table::body(s, k, block, &id, locked, focused)
        } else {
            let mut content = col().key(format!("body-{id}")).w_full();

            // The field stands under the read text on the one box: the field draws the words and the
            // caret while the read text, drawn after it, takes the pointer and paints the selection.
            if focused {
                content =
                    content.child(field().pin(Some(0.0), Some(0.0), Some(0.0), None).w_full());
            }

            content.child(read(
                s,
                k,
                block,
                &id,
                focused || block.kind == markdown::Block::Image,
                locked,
                copy_breaks(s, index),
            ))
        }
    };

    let content = match block.kind {
        markdown::Block::Heading(_) => col().w_full().child(body),
        markdown::Block::Bullet | markdown::Block::Numbered | markdown::Block::Task(_) => {
            super::editor_lists::row_content(k, block, &id, numbered, locked, body)
        }
        markdown::Block::Quote => super::quote::block(k, body),
        markdown::Block::Code => col().w_full().child(
            col()
                .key("code-box")
                .w_full()
                .fill(k.c.layer_02)
                .radius(k.radius.md)
                .pt(space::SM)
                .pb(space::LG)
                .pl(space::LG)
                .pr(space::SM)
                .child(
                    row()
                        .key(format!("code-head-{id}"))
                        .w_full()
                        .h(theme::ROW_HEIGHT)
                        .items_center()
                        .gap(space::XS)
                        .mb(space::XS)
                        .child(
                            row()
                                .key("code-title-slot")
                                .grow(1.0)
                                .min_w(0.0)
                                .child(blocks::title::control(s, k, block, &id, locked)),
                        )
                        .child(
                            row()
                                .key("code-actions")
                                .items_center()
                                .gap(space::XS)
                                .shrink()
                                .child(blocks::code_language::button(s, k, block, &id, locked))
                                .child(blocks::code_language::copy_button(k, &id)),
                        ),
                )
                .child(body),
        ),
        markdown::Block::Table => col().w_full().child(body),
        markdown::Block::Divider => col().w_full().child(super::divider::block(k, &id)),
        markdown::Block::Image => col()
            .w_full()
            .child(super::photos::block(s, k, block, &id, locked, body)),
        markdown::Block::Video => {
            let icon = &crate::icons::VIDEO;
            let label = words::text(Message::VideoBlock).into_owned();
            let caption = block.alt.as_deref().filter(|alt| !alt.is_empty());
            let mut embed = col()
                .key(format!("embed-{id}"))
                .w_full()
                .h(theme::block::EMBED_HEIGHT)
                .fill(k.c.layer_02)
                .radius(k.radius.md)
                .center()
                .gap(space::SM)
                .px(space::SM)
                .on_press({
                    let id = id.clone();

                    move |s: &mut Screen, tx: &mut Tx| select_embed(s, tx, &id, locked)
                })
                .child(rune::icon(icon, font::XXL).color(k.c.icon_muted))
                .child(
                    text(label)
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .max_lines(1),
                );

            if let Some(caption) = caption {
                embed = embed.child(
                    text(caption.to_string())
                        .font(k.ty.small)
                        .color(k.c.text_faint)
                        .max_lines(2),
                );
            }

            col().w_full().child(embed.child(body))
        }
        markdown::Block::Text => col().w_full().child(body),
    };

    let ink = match (agent, peer) {
        (true, _) => Some(k.c.text_accent),
        (false, Some(_)) => Some(k.c.info.fg),
        _ => None,
    };
    let (mut before, after) = match block.kind {
        markdown::Block::Heading(_) => (theme::block::HEADING_BEFORE, theme::block::HEADING_AFTER),
        markdown::Block::Bullet | markdown::Block::Numbered | markdown::Block::Task(_) => {
            (0.0, 0.0)
        }
        markdown::Block::Quote
        | markdown::Block::Code
        | markdown::Block::Table
        | markdown::Block::Image
        | markdown::Block::Video
        | markdown::Block::Divider => (theme::block::EMBED_BEFORE, theme::block::EMBED_AFTER),
        markdown::Block::Text => (theme::block::TEXT_BEFORE, theme::block::TEXT_AFTER),
    };

    if index == 0 {
        before = 0.0;
    }

    let mut wrap = col().key(format!("wrap-{id}")).pt(before).pb(after);

    if locked {
        wrap = wrap.child(
            el().key(format!("lock-{id}"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(k.c.page.mix(k.c.info.fg, 0.04))
                .border_sides([0.0, 0.0, 0.0, stroke::HAIRLINE], k.c.border_strong),
        );
    }

    if let Some(ink) = ink {
        // The mark is its own layer under the words, so it can fade out when the step ends.
        // Its box reaches past the text guide on both sides, and its air is even around the words.
        let wash = space::SM;

        wrap = wrap
            .pt(wash)
            .pb(wash)
            .mt(before - wash)
            .mb(after - wash)
            .ml(-space::MD)
            .mr(-space::MD)
            .pl(space::MD)
            .pr(space::MD)
            .child(
                el().key(format!("mark-{id}"))
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(k.c.page.mix(ink, 0.035))
                    .border_sides([0.0, 0.0, 0.0, stroke::MARKER], ink)
                    .opacity(s.agent_mark_opacity()),
            );
    }

    let drop_id = id.clone();
    let hover_id = id.clone();
    let move_id = id.clone();

    wrap.child(content)
        .on_drop_files(move |s: &mut Screen, files, tx| s.drop_photo_on_block(&drop_id, files, tx))
        .on_drop_hover(move |s: &mut Screen, over, _| s.photo_drop_hover(&hover_id, over))
        .on_drop_move(move |s: &mut Screen, point, _| s.photo_drop_move(&move_id, point.y, point.h))
}

// The document's own name, always at the largest heading's size. Its row carries the name, so the
// field is where a person reads and changes it.
fn title(s: &Screen, k: &Kit) -> El {
    TextInput::new(&s.title)
        .plain()
        .label(words::text(Message::Title).into_owned())
        .placeholder(words::text(Message::Untitled).into_owned())
        .text_style(TextStyle {
            size: font::XXXXL,
            weight: 600.0,
            // The line height follows the size, so the title is not drawn in the body's box.
            line_height: 0.0,
            ..k.ty.ui_medium
        })
        .height(theme::TITLE)
        .width(None)
        // A press takes the whole name, so the first keystroke replaces it, as a row's name does.
        .select_all_on_focus(true)
        .on_edit(|s: &mut Screen| &mut s.title)
        .on_submit(|s: &mut Screen, tx: &mut rune::Tx| {
            s.commit_title();
            s.focus_first_field();
            tx.instant();
        })
        .on_blur(|s: &mut Screen, _: &mut rune::Tx| s.commit_title())
        // The field takes Escape before the window's key handler sees it, as a row's name does.
        .on_key(|s: &mut Screen, event: &rune::KeyEvent, _: &mut rune::Tx| {
            let escape = event.key == rune::Key::Escape;

            if escape {
                s.cancel_title();
            }

            escape
        })
        .build(k)
        .key("doc-title")
        // The input insets its own text by the field's padding; the title stands on the document's
        // guide, so that inset comes back off both sides.
        .ml(-space::SM)
        .mr(-space::SM)
        .no_focus_ring()
}

fn empty(s: &Screen, k: &Kit) -> El {
    let none = s.documents.is_empty();
    let message = if none {
        Message::EmptyList
    } else {
        Message::PickDocument
    };
    let mut children = vec![
        text(words::text(message).into_owned())
            .font(k.ty.ui)
            .color(k.c.text_muted),
    ];

    if none {
        children.push(
            Button::new(words::text(Message::NewDocument).into_owned())
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut Screen| s.new_document(None))
                .build(k)
                .key("empty-new-document"),
        );
    }

    col()
        .key("pane")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .fill(k.c.page)
        .gap(space::MD)
        .center()
        .children(children)
}
