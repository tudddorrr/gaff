use rune::{El, col, row};
use rune_kit::Kit;

use crate::theme::space;

// One quote block: its pressed surface and left bar around the field or read text.
pub(super) fn block(k: &Kit, body: El) -> El {
    col().w_full().child(
        row()
            .key("quote-row")
            .w_full()
            .fill(k.c.pressed)
            .border_sides([0.0, 0.0, 0.0, space::XXS], k.c.text_faint)
            .py(space::SM)
            .pl(space::LG)
            .pr(space::MD)
            .child(col().key("quote-field").grow(1.0).min_w(0.0).child(body)),
    )
}
