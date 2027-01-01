use rune::{El, ScrollSpec, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit, TextArea};

use crate::icons as marks;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space};

/// The room's lines and the field a person asks from, on a card of its own.
pub fn chat(s: &Screen, k: &Kit) -> El {
    let width = s.chat_width;
    // Without a model, an address and a key, there is nothing to ask: the card says so instead.
    let held = match s.agent_ready() {
        true => ready(s, k, width),
        false => no_agent(k, width),
    };

    // The card keeps 8 of air round it, so it reads as a thing on the window and not a column.
    row()
        .key("chat-wrap")
        .w(width + space::SM)
        .h_full()
        .shrink()
        // No air on the grip's side: the card sits against the edge the drag finds.
        .pt(space::SM)
        .pr(space::SM)
        .pb(space::SM)
        .child(held)
}

// The card's own chrome: its fill, hairline, corner and padding.
fn card(k: &Kit, width: f32) -> El {
    col()
        .key("chat")
        .w(width)
        .grow(1.0)
        .min_w(0.0)
        .padding(space::MD)
        .gap(space::MD)
        .radius(k.radius.sm)
        .border(theme::stroke::HAIRLINE, k.c.border_base)
        .fill(k.c.bg_base)
}

fn ready(s: &Screen, k: &Kit, width: f32) -> El {
    let mut body = col()
        .key("chat-body")
        .w_full()
        .gap(space::LG)
        .grow(1.0)
        .min_h(0.0)
        .selection_group(true);

    if s.chat.is_empty() {
        body = body.child(
            text(words::text(Message::FirstMessage).into_owned())
                .font(k.ty.ui)
                .color(k.c.text_faint),
        );
    }

    for (index, entry) in s.chat.iter().enumerate() {
        let who = match entry.agent {
            true => s
                .agent_name()
                .unwrap_or_else(|| words::text(Message::Someone).into_owned()),
            false => s
                .person_name(&entry.author)
                .unwrap_or_else(|| words::text(Message::Someone).into_owned()),
        };
        let ink = match entry.agent {
            true => k.c.text_accent,
            false => k.c.text_muted,
        };

        body = body.child(
            col()
                .key(format!("message/{index}"))
                .w_full()
                .gap(space::XS)
                .child(
                    text(who)
                        .font(k.ty.small)
                        .color(ink)
                        .selectable(true)
                        .selection_color(k.selection()),
                )
                .child(
                    text(entry.text.clone())
                        .font(k.ty.ui)
                        .color(k.c.text_base)
                        .wrap()
                        .w_full()
                        .selectable(true)
                        .copy_breaks(1, 2)
                        .selection_color(k.selection()),
                ),
        );
    }

    let card = card(k, width)
        .child(
            row()
                .key("chat-header")
                .w_full()
                .h(space::XL)
                .items_center()
                .child(
                    text(words::text(Message::Chat).into_owned())
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base),
                ),
        )
        .child(
            col()
                .key("chat-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                // The newest line stays in view while a person is at the foot of the room. Scrolling
                // up lets go, so reading back is never pulled away under them.
                .child(body.scroll(ScrollSpec::stick_bottom()).grow(1.0).min_h(0.0)),
        );

    card.child(composer(s, k))
}

// The no-agent state: one block at the card's head, and no field under it.
fn no_agent(k: &Kit, width: f32) -> El {
    card(k, width).child(
        col()
            .key("no-agent")
            .w_full()
            .gap(space::MD)
            .child(icon(&marks::AGENTS, theme::font::XXL).color(k.c.text_muted))
            .child(
                text(words::text(Message::NoAgentYet).into_owned())
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base),
            )
            .child(
                text(words::text(Message::NoAgentText).into_owned())
                    .font(k.ty.ui)
                    .color(k.c.text_muted)
                    .wrap()
                    .w_full(),
            )
            .child(
                Button::new(words::text(Message::SetUpAgent).into_owned())
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut Screen, tx: &mut Tx| {
                        s.open_settings();
                        tx.instant();
                    })
                    .build(k)
                    .key("set-up-agent"),
            ),
    )
}

// The field to ask from: the page's own ground inside the card, with the send mark at its end.
// While a run holds the document the mark stands faint and a press sends nothing.
fn composer(s: &Screen, k: &Kit) -> El {
    let ink = match s.agent_busy() {
        true => k.c.text_faint,
        false => k.c.text_accent,
    };

    row()
        .key("composer")
        .w_full()
        // The mark takes the same air on its edge as the words take on theirs.
        .pl(space::MD)
        .pr(space::MD)
        .gap(space::XS)
        .items_end()
        .radius(k.radius.sm)
        .fill(k.c.page)
        .child(
            col()
                .key("draft-wrap")
                .w_full()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(
                    TextArea::new(&s.draft)
                        .plain()
                        .auto_grow(1, 6)
                        .width(None)
                        .label(words::text(Message::AskPlaceholder).into_owned())
                        .placeholder(words::text(Message::AskPlaceholder).into_owned())
                        .on_edit(|s: &mut Screen| &mut s.draft)
                        .on_submit(|s: &mut Screen, _: &mut Tx| s.send())
                        .build(k)
                        .key("draft")
                        .w_full(),
                ),
        )
        .child(
            row().h(theme::space::XXXL).items_center().child(
                icon(&marks::SEND, theme::font::MD)
                    .key("chat-send")
                    .role("button")
                    .label(words::text(Message::Send).into_owned())
                    .color(ink)
                    .cursor(rune::Cursor::Pointer)
                    .on_press(|s: &mut Screen| s.send()),
            ),
        )
}
