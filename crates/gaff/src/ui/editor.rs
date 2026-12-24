use rune::{Cx, El, Link, ScrollSpec, TextStyle, Transition, Tx, col, el, row, text};
use rune_kit::{Button, Checkbox, ControlSize, Kit, TextArea, TextInput};

use crate::icons as marks;
use crate::screen::{Chosen, HoveredLink, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, font, space, stroke};
use crate::ui::blocks;
use crate::ui::markdown;

pub fn pane(s: &Screen, k: &Kit, cx: &mut Cx<Screen>, bar_min: f32) -> El {
    // The pane shares the row with the tree and the chat, so it takes what they leave.
    let Some(_) = s.open else {
        return empty(s, k);
    };

    if !s.restored_marks().is_empty() {
        cx.mark_texts(s.restored_marks().iter().cloned());
    }

    let numbers = super::editor_lists::numbers(&s.blocks);

    let mut views: Vec<El> = Vec::with_capacity(s.blocks.len());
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

            views.push(
                col()
                    .key(format!("lists-{}", s.blocks[run_start].id))
                    .w_full()
                    .gap(space::LG)
                    .pt(theme::block::LIST_BEFORE)
                    .pb(theme::block::LIST_AFTER)
                    .children(groups),
            );

            continue;
        }

        views.push(block_view(s, k, index, numbers[index]));
        index += 1;
    }

    // A readable column, 32 either side, so the text never runs the window's whole width.
    let doc = col()
        .key("doc")
        .w_full()
        .max_w(theme::DOC)
        .grow(1.0)
        .min_h(0.0)
        // The document grows past the window, so the pane scrolls it and the caret follows.
        .child(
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
                        .pb(theme::OVERSCROLL)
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
    // The agent's bar floats over the foot of the middle column, so the page never shifts when
    // a run starts or stops.
    if let Some((name, step, rise)) = s.agent_bar() {
        pane = pane.child(agent_bar(
            k,
            BarView {
                name,
                step,
                prev: s.agent_status_prev(),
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
                                        .font(k.ty.small)
                                        .color(k.c.text_base)
                                        .max_lines(1)
                                        .truncate()
                                        .shrink()
                                        .min_w(0.0),
                                ),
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
    let editable = s
        .blocks
        .iter()
        .find(|block| block.id == focused)
        .is_some_and(|block| {
            !matches!(block.kind, markdown::Block::Image | markdown::Block::Video)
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
// mark in a column of its own, a quote its bar, and code its band. An image, a table and a video
// are drawn whole; their text is stored on the block and edited later.
pub(super) fn block_view(s: &Screen, k: &Kit, index: usize, numbered: usize) -> El {
    let block = &s.blocks[index];
    let id = block.id.clone();
    let agent = s.agent_marks_block(index);
    let locked = s.block_locked(index);
    let peer = s
        .peers
        .iter()
        .find(|peer| !peer.agent && peer.block == Some(index));
    let drawn = markdown::block_draw(block.kind, &block.edit.text, k);
    let field_key = Screen::block_key(&id);
    let embedded = matches!(block.kind, markdown::Block::Image | markdown::Block::Video);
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
            content = content.child(field().pin(Some(0.0), Some(0.0), Some(0.0), None).w_full());
        }

        content.child(read(k, block.kind, &block.edit.text, &id, focused, locked))
    };

    let content = match block.kind {
        markdown::Block::Heading(_) => col().w_full().child(body),
        markdown::Block::Bullet | markdown::Block::Numbered | markdown::Block::Task(_) => {
            let mark: El = match block.kind {
                markdown::Block::Task(checked) => {
                    let name = match block.edit.text.trim() {
                        "" => words::text(Message::TaskList).into_owned(),
                        text => text.to_string(),
                    };
                    let toggled = id.clone();

                    Checkbox::new(checked)
                        .hide_label()
                        .disabled(locked)
                        .on_toggle(move |s: &mut Screen| s.toggle_task(&toggled))
                        .build(k)
                        .label(name)
                        .key(format!("check-{id}"))
                }
                markdown::Block::Numbered => {
                    text(super::editor_lists::ordered_mark(numbered, block.depth))
                        .font(theme::body_style(k))
                        .color(k.c.text_muted)
                        .max_lines(1)
                        .a11y_hidden()
                }
                _ => text(words::text(Message::BulletMark).into_owned())
                    .font(theme::body_style(k))
                    .color(k.c.text_muted)
                    .max_lines(1)
                    .a11y_hidden(),
            };
            col().w_full().child(
                row()
                    .key("list-row")
                    .w_full()
                    .pl(block.depth as f32 * theme::INDENT)
                    .gap(space::SM)
                    .items_start()
                    .child(
                        row()
                            .key("list-mark")
                            .w(space::XXL)
                            .h(font::SM * theme::LINE)
                            .justify_center()
                            .items_center()
                            .child(mark),
                    )
                    .child(col().key("list-field").grow(1.0).min_w(0.0).child(body)),
            )
        }
        markdown::Block::Quote => col().w_full().child(
            row()
                .key("quote-row")
                .w_full()
                .fill(k.c.layer_01)
                .border_sides([stroke::MARKER, 0.0, 0.0, 0.0], k.c.border_strong)
                .pl(space::SM)
                .child(col().key("quote-field").grow(1.0).min_w(0.0).child(body)),
        ),
        markdown::Block::Code => col().w_full().child(
            col()
                .key("code-box")
                .w_full()
                .fill(k.c.layer_02)
                .radius(k.radius.md)
                .padding(space::SM)
                .child(body),
        ),
        markdown::Block::Table => col().w_full().child(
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
    let (before, after) = match block.kind {
        markdown::Block::Heading(_) => (theme::block::HEADING_BEFORE, theme::block::HEADING_AFTER),
        markdown::Block::Bullet | markdown::Block::Numbered | markdown::Block::Task(_) => {
            (0.0, 0.0)
        }
        markdown::Block::Quote
        | markdown::Block::Code
        | markdown::Block::Table
        | markdown::Block::Image
        | markdown::Block::Video => (theme::block::EMBED_BEFORE, theme::block::EMBED_AFTER),
        markdown::Block::Text => (theme::block::TEXT_BEFORE, theme::block::TEXT_AFTER),
    };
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

    wrap.child(content)
}

// One block's read text: the words with their inline marks taken out, styled as the field styles
// them, in the document's selection group. A press puts the caret where it landed. While the block
// is edited the read text stands under the field. It takes the pointer alone and paints nothing,
// so a drag starts in any block and runs across all of them.
// An image or a video has no field of its own, so a press takes the whole block as text the
// selection group can copy and remove.
fn select_embed(s: &mut Screen, tx: &mut Tx, id: &str, locked: bool) {
    if tx.mods().shift {
        return;
    }

    if locked {
        return;
    }

    let Some(block) = s.blocks.iter().find(|block| block.id == id) else {
        return;
    };
    let read = markdown::block_read(block.kind, &block.edit.text, &theme::kit(true));
    let len = read.shown.len();

    s.clear_selection();

    if len > 0 {
        tx.select_text(format!("read-{id}"), 0..len);
    }

    tx.instant();
}

fn read(k: &Kit, kind: markdown::Block, content: &str, id: &str, over: bool, locked: bool) -> El {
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
    let style = theme::body_style(k);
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
                if matches!(kind, markdown::Block::Image | markdown::Block::Video) {
                    select_embed(s, tx, &id, locked);

                    return;
                }

                // With Shift held a press grows the selection the group holds.
                if tx.mods().shift {
                    return;
                }

                if locked {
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
