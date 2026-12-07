use freya::prelude::*;

use crate::keys::Action;
use crate::text::{Message, text};
use crate::theme::{font, space, use_palette};
use crate::ui::{self, Screen, write};

pub fn pane(screen: &Screen, editing: AccessibilityId) -> Element {
    let let_go = ui::release_anywhere(screen);

    if screen.open.read().is_none() {
        return empty(screen);
    }

    rect()
        .expanded()
        .on_mouse_up(let_go)
        .child(
            ResizableContainer::new()
                .direction(Direction::Horizontal)
                .panel(ResizablePanel::new(PanelSize::percent(50.)).child(source(screen, editing)))
                .panel(ResizablePanel::new(PanelSize::percent(50.)).child(preview(screen))),
        )
        .into_element()
}

// A chord belongs to the window, so the field hands it over before it types the letter.
fn hands_over(event: Event<KeyboardEventData>) -> bool {
    !Action::ALL
        .into_iter()
        .any(|action| action.chord().holds(&event.key, event.modifiers))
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

    rect()
        .expanded()
        .theme_background()
        .font_size(font::MD)
        .child(
            Input::new(value)
                .a11y_id(editing)
                .multiline(true)
                .flat()
                .expanded()
                .auto_focus(!renaming)
                .on_pre_key_down(hands_over)
                .width(Size::fill())
                .height(Size::fill()),
        )
        .into_element()
}

fn preview(screen: &Screen) -> Element {
    let text = screen.text.read().clone();

    ScrollView::new()
        .expanded()
        .child(
            rect()
                .padding(space::LG)
                .theme_color()
                .child(MarkdownViewer::new(text))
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
