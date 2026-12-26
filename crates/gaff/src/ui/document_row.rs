use rune::{El, Tx, icon, row as el_row, text};
use rune_kit::Kit;

use crate::screen::{DocumentHit, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};

/// One document in a list under a field: its mark, title, folders and the press it answers.
pub(super) fn row(
    k: &Kit,
    key: String,
    hit: &DocumentHit,
    active: bool,
    title_width: f32,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    let mut line = el_row()
        .key(key)
        .w_full()
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .gap(space::SM)
        .items_center()
        .radius(k.radius.sm)
        .role("button")
        .label(hit.title.clone())
        .fill(match active {
            true => k.c.pressed,
            false => rune::Color::TRANSPARENT,
        })
        .on_press(press)
        .child(icon(&rune_kit::glyphs::FILE_TEXT, theme::font::SM).color(k.c.text_muted))
        .child(
            text(hit.title.clone())
                .font(k.ty.ui)
                .color(k.c.text_base)
                .max_w(title_width)
                .truncate(),
        );

    if !hit.path.is_empty() {
        line = line.child(
            text(
                words::text(Message::Path {
                    folders: hit.path.clone(),
                })
                .into_owned(),
            )
            .font(k.ty.small)
            .color(k.c.text_faint)
            .truncate(),
        );
    }

    line
}
