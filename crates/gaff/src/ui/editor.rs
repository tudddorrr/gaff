use rune::{Cx, El, Link, ScrollSpec, TextStyle, Transition, Tx, col, row, text};
use rune_kit::{Button, ControlSize, Kit, TextArea, TextInput};

use crate::screen::{Chosen, HoveredLink, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, font, space, stroke};
use crate::ui::blocks;
use crate::ui::markdown;

pub fn pane(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> El {
    // The pane shares the row with the tree and the chat, so it takes what they leave.
    let Some(_) = s.open else {
        return empty(s, k);
    };

    if !s.restored_marks().is_empty() {
        cx.mark_texts(s.restored_marks().iter().cloned());
    }

    let mut numbered = 0usize;
    let mut views: Vec<El> = Vec::with_capacity(s.blocks.len());
    let mut index = 0;

    while index < s.blocks.len() {
        let kind = s.blocks[index].kind;

        if matches!(kind, markdown::Block::Bullet | markdown::Block::Numbered) {
            let start = index;
            let mut items = Vec::new();

            while index < s.blocks.len() && s.blocks[index].kind == kind {
                numbered = match kind == markdown::Block::Numbered {
                    true => numbered + 1,
                    false => 0,
                };
                items.push(block_view(s, k, index, numbered));
                index += 1;
            }

            let key = format!("list-{}", s.blocks[start].id);

            views.push(col().key(key).w_full().children(items));
            numbered = 0;

            continue;
        }

        numbered = 0;
        views.push(block_view(s, k, index, numbered));
        index += 1;
    }

    row()
        .key("pane")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .fill(k.c.page)
        .justify_center()
        // A readable column, 32 either side, so the text never runs the window's whole width.
        .child(
            col()
                .key("doc")
                .w_full()
                .max_w(theme::DOC)
                .grow(1.0)
                .min_h(0.0)
                .child(
                    // The document grows past the window, so the pane scrolls it and the caret
                    // follows.
                    col()
                        .key("doc-scroll")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(
                            col()
                                .key("doc-text")
                                .w_full()
                                .pt(space::XXXL)
                                .pb(space::XXXL)
                                .px(space::XXXL)
                                .gap(space::XXL)
                                .child(title(s, k))
                                .child(
                                    col()
                                        .key("blocks")
                                        .w_full()
                                        .selection_group(true)
                                        .on_selection_change(selection_changed)
                                        .children(views),
                                ),
                        ),
                ),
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
        if s.linking.is_none() && !s.take_link_hold() {
            s.chosen.clear();
            s.selection_marks.clear();
            s.selection_text.clear();
            s.restored_marks.clear();
            s.restored_text.clear();
        }

        return;
    };
    let k = theme::kit(true);
    let mut chosen = Vec::new();

    for text in selection.texts() {
        let Some(id) = text.key().and_then(|key| key.strip_prefix("read-")) else {
            continue;
        };
        let Some(block) = s.blocks.iter().find(|block| block.id == id) else {
            continue;
        };
        let range = text.range();

        if range.is_empty() {
            continue;
        }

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
    let key = format!("read-{focused}");

    if texts.len() == 1 && texts[0].key() == Some(key.as_str()) {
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
// mark in a column of its own, a quote its bar, and code its band. An image, a table and a video
// are drawn whole; their text is stored on the block and edited later.
fn block_view(s: &Screen, k: &Kit, index: usize, numbered: usize) -> El {
    let block = &s.blocks[index];
    let id = block.id.clone();
    let peer = s.peers.iter().find(|peer| peer.block == index);
    let drawn = markdown::block_draw(block.kind, &block.edit.text, k);
    let field_key = Screen::block_key(&id);
    let focused = s.focused_block.as_ref() == Some(&id);

    let field = |s: &Screen| {
        let _ = s;

        TextArea::new(&block.edit)
            .plain()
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
            .on_edit({
                let id = id.clone();

                move |s: &mut Screen| s.edit_mut(&id)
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

    // Every block draws its read text inside the document's selection group. A block the keyboard
    // is in also draws its field under that text. The read text takes the pointer even over the
    // field, so a drag starts in any block and runs across all of them. A press that isn't a drag
    // puts the caret where it landed.
    let body = {
        let mut content = col().key(format!("body-{id}")).w_full();

        // The field stands under the read text on the one box: the field draws the words and the
        // caret while the read text, drawn after it, takes the pointer and paints the selection.
        if focused {
            content = content.child(field(s).pin(Some(0.0), Some(0.0), Some(0.0), None).w_full());
        }

        content.child(read(k, block.kind, &block.edit.text, &id, focused))
    };

    let mut view =
        match block.kind {
            markdown::Block::Heading(_) => col()
                .key(format!("wrap-{id}"))
                .w_full()
                .pt(theme::block::HEADING_BEFORE)
                .pb(theme::block::HEADING_AFTER)
                .child(body),
            markdown::Block::Bullet | markdown::Block::Numbered => {
                let mark = match block.kind {
                    markdown::Block::Bullet => words::text(Message::BulletMark).into_owned(),
                    _ => format!("{numbered}."),
                };

                col()
                    .key(format!("wrap-{id}"))
                    .w_full()
                    .pt(theme::block::LIST_BEFORE)
                    .pb(theme::block::LIST_AFTER)
                    .child(
                        row()
                            .key("list-row")
                            .w_full()
                            .items_start()
                            .child(
                                col().key("list-mark").w(space::XXL).center().child(
                                    text(mark).font(k.ty.ui).color(k.c.text_muted).max_lines(1),
                                ),
                            )
                            .child(col().key("list-field").grow(1.0).min_w(0.0).child(body)),
                    )
            }
            markdown::Block::Quote => col()
                .key(format!("wrap-{id}"))
                .w_full()
                .pt(theme::block::EMBED_BEFORE)
                .pb(theme::block::EMBED_AFTER)
                .child(
                    row()
                        .key("quote-row")
                        .w_full()
                        .fill(k.c.layer_01)
                        .border_sides([stroke::MARKER, 0.0, 0.0, 0.0], k.c.border_strong)
                        .pl(space::SM)
                        .child(col().key("quote-field").grow(1.0).min_w(0.0).child(body)),
                ),
            markdown::Block::Code => col()
                .key(format!("wrap-{id}"))
                .w_full()
                .pt(theme::block::EMBED_BEFORE)
                .pb(theme::block::EMBED_AFTER)
                .child(
                    col()
                        .key("code-box")
                        .w_full()
                        .fill(k.c.layer_02)
                        .radius(k.radius.md)
                        .padding(space::SM)
                        .child(body),
                ),
            markdown::Block::Table => col()
                .key(format!("wrap-{id}"))
                .w_full()
                .pt(theme::block::EMBED_BEFORE)
                .pb(theme::block::EMBED_AFTER)
                .child(
                    col()
                        .key("table-box")
                        .w_full()
                        .border(stroke::HAIRLINE, k.c.border_base)
                        .radius(k.radius.md)
                        .padding(space::SM)
                        .child(body),
                ),
            markdown::Block::Image | markdown::Block::Video => {
                let (icon, label) = match block.kind {
                    markdown::Block::Image => (
                        &crate::icons::IMAGE,
                        words::text(Message::ImageBlock).into_owned(),
                    ),
                    _ => (
                        &crate::icons::VIDEO,
                        words::text(Message::VideoBlock).into_owned(),
                    ),
                };
                let caption = match &block.alt {
                    Some(alt) if !alt.is_empty() => alt.clone(),
                    _ => block.edit.text.clone(),
                };

                col()
                    .key(format!("wrap-{id}"))
                    .w_full()
                    .pt(theme::block::EMBED_BEFORE)
                    .pb(theme::block::EMBED_AFTER)
                    .child(
                        col()
                            .key(format!("embed-{id}"))
                            .w_full()
                            .h(theme::block::EMBED_HEIGHT)
                            .fill(k.c.layer_02)
                            .radius(k.radius.md)
                            .center()
                            .gap(space::SM)
                            .child(rune::icon(icon, space::XXL).color(k.c.icon_muted))
                            .child(
                                text(label)
                                    .font(k.ty.small)
                                    .color(k.c.text_muted)
                                    .max_lines(1),
                            )
                            .child(
                                text(caption)
                                    .font(k.ty.small)
                                    .color(k.c.text_faint)
                                    .max_lines(2),
                            ),
                    )
            }
            markdown::Block::Text => col()
                .key(format!("wrap-{id}"))
                .w_full()
                .pt(theme::block::TEXT_BEFORE)
                .pb(theme::block::TEXT_AFTER)
                .child(body),
        };

    if let Some(peer) = peer {
        let ink = match peer.agent {
            true => k.c.text_accent,
            false => k.c.info.fg,
        };

        view = view
            .fill(k.c.layer_01)
            .border_sides([stroke::MARKER, 0.0, 0.0, 0.0], ink);
    }

    view
}

// One block's read text: the words with their inline marks taken out, styled as the field styles
// them, in the document's selection group. A press puts the caret where it landed. While the block
// is edited the read text stands under the field. It takes the pointer alone and paints nothing,
// so a drag starts in any block and runs across all of them.
fn read(k: &Kit, kind: markdown::Block, content: &str, id: &str, over: bool) -> El {
    let read = markdown::block_read(kind, content, k);
    let empty = content.trim().is_empty();
    let shown = match empty {
        // The node stays in the view with a glyph that draws nothing, so it never fades in when
        // the first word lands. An empty block keeps one line for a press.
        true => "\u{200b}".to_string(),
        false => read.shown.clone(),
    };
    let spans = match empty {
        true => Vec::new(),
        false => read.spans.clone(),
    };
    // The field draws its own underline while it is edited; the read text's underline waits until
    // the block is read. A strikethrough line is only ever drawn here, in the text's ink, so it
    // stays visible over the field the read text covers.
    let spans = match over {
        true => spans
            .into_iter()
            .map(|mut span| {
                if span.underline.is_some() {
                    span.underline = Some(rune::Color::TRANSPARENT);
                }

                span
            })
            .collect(),
        false => spans,
    };
    let strikes: Vec<(usize, usize, Option<rune::Color>)> = read
        .strikes
        .iter()
        .map(|range| (range.start, range.end, Some(k.c.text_base)))
        .collect();
    let key = format!("read-{id}");
    let style = TextStyle {
        size: font::SM,
        line_height: font::SM * theme::LINE,
        ..k.ty.ui
    };
    let link_parts = read.links.clone();
    let hover_links: Vec<(std::ops::Range<usize>, String)> = link_parts
        .iter()
        .map(|(_, raw, url)| (raw.clone(), url.clone()))
        .collect();
    let hover_block = id.to_string();

    let mut view = text(shown)
        .font(style)
        .color(match over {
            true => rune::Color::TRANSPARENT,
            false => k.c.text_base,
        })
        .spans(spans)
        .strikes(strikes)
        .w_full()
        .wrap()
        .selectable(true)
        // Blocks copy with a blank line between them, as they read.
        .copy_breaks(2, 2)
        // A press leaves the keyboard where it is. A drag never blinks the field away, and a
        // press on one block doesn't take the keyboard before its release moves it.
        .preserve_focus_on_press(true)
        // The document and its fields paint one selection, the accent the kit gives a field.
        .selection_color(k.selection())
        // The block never fades in or out. The field and the read text swap under the pointer.
        .transition(Transition::none())
        .key(key.clone())
        .on_press({
            let id = id.to_string();

            move |s: &mut Screen, tx: &mut Tx| {
                // With Shift held a press grows the selection the group holds.
                if tx.mods().shift {
                    return;
                }

                s.clear_selection();

                let Some(point) = tx.press_point() else {
                    return;
                };
                let (id, key, read) = (id.clone(), key.clone(), read.clone());

                tx.text_offset_at(
                    key,
                    point.window_x,
                    point.window_y,
                    move |s: &mut Screen, at: Option<usize>, tx: &mut Tx| {
                        let Some(block) = s.blocks.iter().find(|block| block.id == id) else {
                            return;
                        };
                        let raw = match at {
                            Some(at) => read.raw_at(&block.edit.text, at),
                            None => 0,
                        };

                        s.edit_block_at(&id, raw);
                        // The pressed block takes the field at once, without fading in.
                        tx.instant();
                    },
                );
            }
        });

    if !link_parts.is_empty() {
        for (index, (label, _, _)) in link_parts.iter().enumerate() {
            view = view.link(Link::new(label.clone(), index.to_string()));
        }

        view = view.on_link_hover(
            move |s: &mut Screen, id: Option<&str>, rect: Option<[f32; 4]>, _: &mut Tx| match (
                id.and_then(|id| id.parse::<usize>().ok()),
                rect,
            ) {
                (Some(index), Some(rect)) => {
                    if let Some((raw, url)) = hover_links.get(index) {
                        s.hover_link(HoveredLink {
                            block: hover_block.clone(),
                            url: url.clone(),
                            raw: raw.clone(),
                            rect,
                        });
                    }
                }
                _ => s.leave_link(&hover_block),
            },
        );
    }

    view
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
            ..k.ty.ui
        })
        .height(theme::TITLE)
        .width(None)
        // A press takes the whole name, so the first keystroke replaces it, as a row's name does.
        .select_all_on_focus(true)
        .on_edit(|s: &mut Screen| &mut s.title)
        .on_submit(|s: &mut Screen, tx: &mut rune::Tx| {
            s.commit_title();

            if let Some(id) = s.blocks.first().map(|block| block.id.clone()) {
                s.focus_block(&id, 0);
                tx.instant();
            }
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
        .mr(space::SM)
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
