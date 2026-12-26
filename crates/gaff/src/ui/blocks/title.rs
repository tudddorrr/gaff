use rune::{El, Key, KeyEvent, TextEdit, Tx};
use rune_kit::{Kit, TextInput};

use crate::screen::{LiveBlock, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};

pub(crate) fn key(id: &str) -> String {
    format!("code-title-{id}")
}

// One title field in both states, so a press opens the caret in the same box it showed.
fn field(k: &Kit, edit: &TextEdit, label: String) -> TextInput {
    TextInput::new(edit)
        .plain()
        .label(label)
        .text_style(super::code_style(k))
        .width(None)
        .height(theme::ROW_HEIGHT)
}

/// The title field at the left of a code block's header, showing the title or the placeholder
/// until a press opens it for typing.
pub(crate) fn control(s: &Screen, k: &Kit, block: &LiveBlock, id: &str, locked: bool) -> El {
    let named = block.title.clone().unwrap_or_default();
    let label = match named.is_empty() {
        true => words::text(Message::AddTitle).into_owned(),
        false => words::text(Message::EditCodeTitle {
            name: named.clone(),
        })
        .into_owned(),
    };

    if s.code_title_block.as_deref() == Some(id) {
        return field(k, &s.code_title, label)
            .select_all_on_focus(true)
            .on_edit(|s: &mut Screen| &mut s.code_title)
            .on_submit(|s: &mut Screen, tx: &mut Tx| {
                s.submit_code_title();
                tx.instant();
            })
            .on_blur(|s: &mut Screen, _: &mut Tx| s.commit_code_title())
            .on_key(|s: &mut Screen, event: &KeyEvent, tx: &mut Tx| {
                if event.key == Key::Escape {
                    s.cancel_code_title();
                    tx.instant();

                    return true;
                }

                false
            })
            .build(k)
            .key(key(id))
            .ml(-space::SM)
            .no_focus_ring()
            .grow(1.0)
            .min_w(0.0);
    }

    let rest = TextEdit::new(&named);
    let mut input = field(k, &rest, label).on_edit(|s: &mut Screen| &mut s.code_title);

    if locked {
        input = input.read_only(true);
    } else {
        let open_id = id.to_string();

        input = input.on_focus_change(move |s: &mut Screen, focused: bool, tx: &mut Tx| {
            if focused && s.start_code_title(&open_id) {
                tx.instant();
            }
        });
    }

    input
        .build(k)
        .key(format!("code-title-button-{id}"))
        .ml(-space::SM)
        .no_focus_ring()
        .grow(1.0)
        .min_w(0.0)
}
