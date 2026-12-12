use rune::{El, col, text};
use rune_kit::Kit;

use crate::screen::Status;
use crate::text as words;
use crate::theme::space;

/// The window before a server answers: where it looked, and what it found.
pub fn screen(status: &Status, k: &Kit) -> El {
    let detail = status
        .detail
        .clone()
        .map(|message| words::text(message).into_owned())
        .unwrap_or_default();
    let mut children = vec![
        text(detail)
            .font(k.ty.ui)
            .color(k.c.text_muted)
            .max_lines(3),
    ];

    if let Some(address) = &status.address {
        children.push(
            text(address.clone())
                .font(k.ty.small)
                .color(k.c.text_faint)
                .max_lines(2),
        );
    }

    col()
        .key("offline")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .gap(space::SM)
        .center()
        .children(children)
}
