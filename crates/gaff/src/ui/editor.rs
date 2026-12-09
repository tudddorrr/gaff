use freya::prelude::*;

use crate::keys;
use crate::text::{Message, text};
use crate::theme::{self, font, space, stroke, use_palette};
use crate::ui::switch::{Choice, switch};
use crate::ui::{self, Row, Screen, write};

pub fn pane(screen: &Screen, editing: AccessibilityId) -> Element {
    let let_go = ui::release_anywhere(screen);

    // The pane shares the row with the sidebar and the chat, so it takes what they leave.
    if screen.open.read().is_none() {
        return rect()
            .width(Size::flex(1.))
            .height(Size::fill())
            .child(empty(screen))
            .into_element();
    }

    // One view at a time. The bar's switcher swaps what the pane holds and never adds a column.
    let content = match *screen.edit.read() {
        true => source(screen, editing),
        false => preview(screen),
    };

    rect()
        .width(Size::fill())
        .height(Size::fill())
        .on_mouse_up(let_go)
        .child(bar(screen))
        .child(content)
        .into_element()
}

// The bar names the document at its left end and switches the view at its right. It takes the
// height the sidebar's brand row takes, so the two stand on one line, and a hairline closes it.
fn bar(screen: &Screen) -> Element {
    let palette = use_palette();

    rect()
        .width(Size::fill())
        // The bar keeps the sidebar's own inset above it, so the name and the marks stand on the
        // brand's line, and the row keeps the same air below so the hairline sits even with it.
        .padding((space::MD, 0., 0., 0.))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .height(Size::px(theme::BAR_HEIGHT))
                .cross_align(Alignment::Center)
                .main_align(Alignment::SpaceBetween)
                .padding((0., space::LG, 0., space::LG))
                .margin((0., 0., space::MD, 0.))
                .child(title(screen))
                .child(switch(
                    [Choice::editor(), Choice::preview()],
                    match *screen.edit.read() {
                        true => 0,
                        false => 1,
                    },
                    false,
                    {
                        let screen = screen.clone();

                        move |pick| screen.show_edit(pick == 0)
                    },
                ))
                .into_element(),
        )
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(stroke::HAIRLINE))
                .background(palette.hairline)
                .into_element(),
        )
        .into_element()
}

fn title(screen: &Screen) -> Element {
    let name = screen
        .open
        .read()
        .clone()
        .and_then(|document| screen.name_of(&Row::Document(document)))
        .unwrap_or_default();

    label()
        .body()
        .theme_color()
        .max_lines(1)
        .text(name)
        .into_element()
}

fn source(screen: &Screen, editing: AccessibilityId) -> Element {
    let screen = screen.clone();
    let renaming = screen.renaming.read().is_some();
    let value = WritableSetter::new(screen.text, move |text: String| {
        if let Some(replica) = &*screen.replica.read() {
            replica.set_text(&text);
        }

        write(screen.text, text);
    });

    // The field carries its own inset, so the pane adds none: one padding, in one place.
    rect()
        .width(Size::fill())
        .height(Size::flex(1.))
        .theme_background()
        .font_size(font::MD)
        .child(
            Input::new(value)
                .a11y_id(editing)
                .multiline(true)
                .flat()
                .expanded()
                .auto_focus(!renaming)
                .on_pre_key_down(keys::hands_over)
                .width(Size::fill())
                .height(Size::fill()),
        )
        .into_element()
}

fn preview(screen: &Screen) -> Element {
    rect()
        .width(Size::fill())
        .height(Size::flex(1.))
        .child(
            ScrollView::new()
                .expanded()
                .child(
                    rect()
                        // The same inset the field gives its own text, so the view swaps in place.
                        .padding(space::LG)
                        .theme_color()
                        .child(MarkdownViewer::new(screen.text.read().clone()))
                        .into_element(),
                )
                .into_element(),
        )
        .into_element()
}

fn empty(screen: &Screen) -> Element {
    let palette = use_palette();
    let empty = screen.documents.read().is_empty();
    let mut children = vec![
        label()
            .body()
            .color(palette.muted)
            .text(text(if empty {
                Message::EmptyList
            } else {
                Message::PickDocument
            }))
            .into_element(),
    ];

    if empty {
        let screen = screen.clone();
        let create = move |_: Event<PressEventData>| screen.new_document(None);

        children.push(
            Button::new()
                .child(text(Message::NewDocument).into_owned())
                .on_press(create)
                .into_element(),
        );
    }

    rect()
        .expanded()
        .center()
        .spacing(space::MD)
        .theme_background()
        .children(children)
        .into_element()
}
