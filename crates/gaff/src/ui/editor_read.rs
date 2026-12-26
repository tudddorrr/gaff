use rune::{El, Link, Transition, Tx, text};
use rune_kit::Kit;

use crate::screen::{HoveredLink, LiveBlock, Screen};
use crate::theme::{self, font};
use crate::ui::markdown;

// An image or a video has no field of its own, so a press takes the whole block as text the
// selection group can copy and remove.
pub(super) fn select_embed(s: &mut Screen, tx: &mut Tx, id: &str, locked: bool) {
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

pub(super) fn copy_breaks(s: &Screen, index: usize) -> (u8, u8) {
    let empty = |block: &&LiveBlock| block.edit.text.trim().is_empty();
    let before = s.blocks[..index].iter().rev().take_while(empty).count();
    let after = s.blocks[index + 1..].iter().take_while(empty).count();

    (
        (2 + before).min(u8::MAX as usize) as u8,
        (2 + after).min(u8::MAX as usize) as u8,
    )
}

// One block's read text: the words with their inline marks taken out, styled as the field styles
// them, in the document's selection group. A press puts the caret where it landed. While the block
// is edited the read text stands under the field. It takes the pointer alone and paints nothing,
// so a drag starts in any block and runs across all of them.
pub(super) fn read(
    k: &Kit,
    block: &LiveBlock,
    id: &str,
    over: bool,
    locked: bool,
    breaks: (u8, u8),
) -> El {
    let kind = block.kind;
    let content = &block.edit.text;
    let read = markdown::block_read_code_language(kind, content, k, block.code_language.as_deref());
    let empty = content.trim().is_empty();
    let shown = match empty {
        // The node stays in the view with no text, so it never fades in when the first word
        // lands, and its fixed height keeps one line for a press.
        true => String::new(),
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
    let line = match kind {
        markdown::Block::Heading(level) => markdown::heading_size(level) * theme::LINE,
        _ => font::SM * theme::LINE,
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
        .line_layouts(match empty {
            true => Vec::new(),
            false => read.line_layouts.clone(),
        })
        // The field paints the nested bars while it is edited, so the read text draws none over it.
        .line_fills(match (empty, over) {
            (true, _) | (_, true) => Vec::new(),
            (false, false) => read.line_fills.clone(),
        })
        .w_full()
        .wrap()
        .selectable(true)
        // Blocks copy with a blank line between them, and each blank block adds another.
        .copy_breaks(breaks.0, breaks.1)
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

    if empty {
        view = view.h(line);
    }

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
