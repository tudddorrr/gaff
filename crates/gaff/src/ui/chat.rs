use freya::icons;
use freya::prelude::*;

use crate::keys;
use crate::sync::ChatEntry;
use crate::text::{Message, text};
use crate::theme::{self, radius, space, stroke, use_palette};
use crate::ui::{Screen, button, sidebar, write};

const LINE_HEIGHT: f32 = space::MD * 3.;

/// The room's chat beside the document. A message goes to the server, and the run answers here.
pub fn panel(screen: &Screen) -> Element {
    let palette = use_palette();
    let field = use_a11y();

    rect()
        .width(Size::fill())
        .height(Size::fill())
        .content(Content::flex())
        .background(palette.raised)
        .border(
            Border::new()
                .width(BorderWidth {
                    left: stroke::HAIRLINE,
                    ..Default::default()
                })
                .fill(palette.hairline),
        )
        .padding(space::MD)
        .spacing(space::SM)
        .child(header(screen))
        .child(lines(screen))
        .child(composer(screen, field))
        .into_element()
}

fn header(screen: &Screen) -> Element {
    let settings = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.open_settings()
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(theme::BAR_HEIGHT))
        .cross_align(Alignment::Center)
        .main_align(Alignment::SpaceBetween)
        .child(label().body().theme_color().text(text(Message::Chat)))
        .child(sidebar::glyph(
            "settings",
            icons::lucide::settings(),
            Message::Settings,
            settings,
        ))
        .into_element()
}

fn lines(screen: &Screen) -> Element {
    let palette = use_palette();
    let entries = screen.chat.read().clone();

    // An empty room names the one thing to do, in the middle of the space it has.
    if entries.is_empty() {
        return rect()
            .width(Size::fill())
            .height(Size::flex(1.))
            .center()
            .child(
                label()
                    .body()
                    .color(palette.muted)
                    .text(text(Message::FirstMessage)),
            )
            .into_element();
    }

    let listed: Vec<Element> = entries.iter().map(|entry| line(screen, entry)).collect();

    rect()
        .width(Size::fill())
        .height(Size::flex(1.))
        .child(
            ScrollView::new().expanded().show_scrollbar(true).child(
                rect()
                    .width(Size::fill())
                    .spacing(space::SM)
                    .children(listed)
                    .into_element(),
            ),
        )
        .into_element()
}

fn line(screen: &Screen, entry: &ChatEntry) -> Element {
    let palette = use_palette();
    let name = match screen.person_name(&entry.author) {
        Some(name) => name,
        None => text(Message::Someone).into_owned(),
    };
    // An agent line takes the accent on its name, so a reply reads apart from the ask.
    let color = if entry.agent {
        palette.accent
    } else {
        palette.muted
    };

    rect()
        .width(Size::fill())
        .spacing(space::XXS)
        .child(label().caption().color(color).text(name))
        .child(label().theme_color().max_lines(12).text(entry.text.clone()))
        .into_element()
}

fn composer(screen: &Screen, field: AccessibilityId) -> Element {
    let palette = use_palette();

    // A message needs a document to answer about, and the field would ask into nothing.
    if screen.open.read().is_none() {
        return label()
            .caption()
            .color(palette.muted)
            .text(text(Message::AskNeedsDocument))
            .into_element();
    }

    let screen_for_value = screen.clone();
    let value = WritableSetter::new(screen.draft, move |draft: String| {
        write(screen_for_value.draft, draft);
    });
    let send = {
        let screen = screen.clone();

        move |_: Event<PressEventData>| screen.send()
    };
    let on_submit = {
        let screen = screen.clone();

        move |_: String| screen.send()
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .spacing(space::SM)
        .content(Content::flex())
        .cross_align(Alignment::Center)
        .child(
            // The field carries its own line and its own name, so it needs no box.
            Input::new(value)
                .a11y_id(field)
                .theme_layout(InputLayoutThemePartial {
                    corner_radius: Some(Preference::Specific(CornerRadius::new_all(radius::SM))),
                    padding: Some(Preference::Specific(Gaps::new_all(space::SM))),
                })
                .width(Size::flex(1.))
                .height(Size::px(LINE_HEIGHT))
                .placeholder(text(Message::AskPlaceholder).into_owned())
                .on_pre_key_down(keys::hands_over)
                .on_submit(on_submit),
        )
        .child(button::primary(Message::Send, send))
        .into_element()
}
