use rune::{El, el};
use rune_kit::Kit;

use crate::text::{self as words, Message};
use crate::theme::stroke;

// One divider block: one hairline across the text column, with its name for readers.
pub(super) fn block(k: &Kit, id: &str) -> El {
    el().key(format!("divider-{id}"))
        .w_full()
        .h(stroke::HAIRLINE)
        .fill(k.c.text_faint)
        .role("separator")
        .label(words::text(Message::Divider).into_owned())
}
