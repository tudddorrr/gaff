use freya::prelude::*;

use crate::screen::Status;
use crate::text::{BRAND, text};
use crate::theme::{font, space, use_palette};

const DEV_HINT: &str = "dev build: pnpm -C server dev";

pub fn offline(status: &Status) -> Element {
    let palette = use_palette();
    let mut children = vec![
        label()
            .font_size(font::XXL)
            .theme_color()
            .text(BRAND)
            .into_element(),
    ];

    if let Some(detail) = status.detail.clone() {
        children.push(
            label()
                .font_size(font::MD)
                .color(palette.muted)
                .text(text(detail))
                .into_element(),
        );
    }

    // The address and the terminal command say nothing to a person, so only a debug build shows them.
    if cfg!(debug_assertions) {
        if let Some(address) = status.address.clone() {
            children.push(
                label()
                    .caption()
                    .color(palette.muted)
                    .text(address)
                    .into_element(),
            );
        }

        children.push(
            label()
                .caption()
                .color(palette.muted)
                .text(DEV_HINT)
                .into_element(),
        );
    }

    rect()
        .expanded()
        .center()
        .spacing(space::SM)
        .theme_background()
        .theme_color()
        .children(children)
        .into_element()
}
