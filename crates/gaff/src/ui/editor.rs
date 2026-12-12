use rune::{El, ScrollSpec, col, row, text};
use rune_kit::{Button, ControlSize, Kit, TextArea};

use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space};
use crate::ui::markdown;

pub fn pane(s: &Screen, k: &Kit) -> El {
    // The pane shares the row with the tree and the chat, so it takes what they leave.
    let Some(_) = s.open else {
        return empty(s, k);
    };

    // The document is the pane, not a card on it: no fill of its own, no sheen, no outline.
    let field = TextArea::new(&s.body)
        .plain()
        .label(words::text(Message::Document).into_owned())
        .width(None)
        .rows(18)
        .scroll_bar(true)
        .return_inserts_newline(true)
        .decorations(markdown::spans(&s.body, k))
        .on_edit(|s: &mut Screen| &mut s.body)
        .build(k)
        .key("editor")
        .no_focus_ring();

    row()
        .key("pane")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .fill(k.c.page)
        .justify_center()
        // A readable column, 48 above the title and 32 either side, so the text never runs the
        // window's whole width.
        .child(
            col()
                .key("doc")
                .w_full()
                .max_w(theme::DOC)
                .grow(1.0)
                .min_h(0.0)
                // The document grows past the window, so the pane scrolls it and the caret follows.
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .key("doc-text")
                        .w_full()
                        .pt(space::XXXXL)
                        .px(space::XXXL)
                        .child(field),
                ),
        )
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
