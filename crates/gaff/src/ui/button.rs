use freya::prelude::*;

use crate::text::{Message, text};
use crate::theme;

/// The window's one filled button, so a Save and a Send read the same.
pub fn primary(name: Message, press: impl FnMut(Event<PressEventData>) + 'static) -> Element {
    Button::new()
        .filled()
        // The button names its own type, so the pane it sits in never sets the size of its word.
        .child(label().font_size(theme::body_size()).text(text(name)))
        .on_press(press)
        .into_element()
}
