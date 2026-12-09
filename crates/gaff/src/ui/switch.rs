use std::rc::Rc;

use freya::icons;
use freya::prelude::*;

use crate::text::{Message, text};
use crate::theme::{radius, space, use_palette};

// A segment holds the mark with a little air around it, and the word when the caller shows one.
const SEGMENT_HEIGHT: f32 = space::XL + space::XS;
const MARK: f32 = space::LG;
const SEGMENT_PAD: f32 = space::SM;

/// One side of a switcher: the mark that stands for it, and the words that name it.
pub struct Choice {
    name: Message,
    mark: &'static str,
    bytes: Bytes,
}

impl Choice {
    /// The document field.
    pub fn editor() -> Self {
        Self {
            name: Message::Editor,
            mark: "pencil",
            bytes: icons::lucide::pencil(),
        }
    }

    /// The rendered document.
    pub fn preview() -> Self {
        Self {
            name: Message::Preview,
            mark: "eye",
            bytes: icons::lucide::eye(),
        }
    }
}

/// Two choices in one box, and the one in force takes the accent on a grey fill. A caller that has
/// no room for words shows the marks alone, and the name still reaches a screen reader.
pub fn switch(
    choices: [Choice; 2],
    chosen: usize,
    words: bool,
    pick: impl Fn(usize) + 'static,
) -> Element {
    let palette = use_palette();
    let pick = Rc::new(pick);

    let mut box_of_choices = rect()
        .horizontal()
        .corner_radius(radius::SM)
        .background(palette.raised)
        .border(
            Border::new()
                .width(crate::theme::stroke::HAIRLINE)
                .fill(palette.hairline),
        )
        .padding(space::XXS)
        .spacing(space::XXS);

    for (index, choice) in choices.into_iter().enumerate() {
        let pressed = Rc::clone(&pick);

        box_of_choices = box_of_choices.child(segment(
            choice,
            chosen == index,
            words,
            move |_: Event<PressEventData>| pressed(index),
        ));
    }

    box_of_choices.into_element()
}

fn segment(
    choice: Choice,
    active: bool,
    words: bool,
    press: impl FnMut(Event<PressEventData>) + 'static,
) -> Element {
    let palette = use_palette();
    let color = match active {
        true => palette.accent,
        false => palette.muted,
    };
    let mut segment = rect()
        .horizontal()
        .height(Size::px(SEGMENT_HEIGHT))
        .cross_align(Alignment::Center)
        .corner_radius(radius::SM)
        .cursor(CursorIcon::Pointer)
        .maybe(active, |segment| segment.background(palette.selected))
        .padding((0., SEGMENT_PAD, 0., SEGMENT_PAD))
        .spacing(space::XS + space::XXS)
        .a11y_alt(text(choice.name.clone()).into_owned())
        .child(
            SvgViewer::new((choice.mark, choice.bytes))
                .color(color)
                .width(Size::px(MARK))
                .height(Size::px(MARK)),
        )
        .on_press(press);

    if words {
        segment = segment.child(label().body().theme_color().text(text(choice.name)));
    }

    segment.into_element()
}
