use rune::{El, TextEdit, Tx, col, icon, row, text, text_input};
use rune_kit::shell::SidebarRow;
use rune_kit::{Kit, TextArea};

use crate::screen::{Field, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, icon as marks, space};
use crate::ui::topbar;

/// The settings page holds the window: a bar with the way back, a rail of pages, one column of
/// fields.
pub fn screen(s: &Screen, k: &Kit, insets: rune::ChromeInsets) -> El {
    let rail = col()
        .key("settings-rail")
        .w(theme::SIDEBAR)
        .h_full()
        .shrink()
        .padding(space::SM)
        .border_sides([0.0, theme::stroke::HAIRLINE, 0.0, 0.0], k.c.border_base)
        .child(
            SidebarRow::new(words::text(Message::Agents).into_owned())
                .icon(&marks::AGENTS)
                .height(theme::ROW_HEIGHT)
                .selected(true)
                .build(k)
                .key("settings-page"),
        );

    col()
        .key("settings")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .child(topbar::back_bar(k, insets, Message::Settings))
        .child(
            row()
                .key("settings-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(rail)
                .child(
                    row()
                        .key("settings-page-body")
                        .grow(1.0)
                        .min_w(0.0)
                        .justify_center()
                        .child(
                            col()
                                .key("settings-column")
                                .w_full()
                                // A column wide enough for a sentence in a field.
                                .max_w(theme::FORM)
                                .pt(space::XXXL)
                                .pb(space::XXXXL)
                                .gap(space::XXL)
                                .child(field(
                                    k,
                                    Message::Name,
                                    &s.agent.name,
                                    None,
                                    s.error(Field::Name),
                                    Some(Message::NameHint),
                                    |s: &mut Screen| &mut s.agent.name,
                                ))
                                .child(multiline(
                                    k,
                                    Message::Instructions,
                                    &s.agent.instructions,
                                    s.error(Field::Instructions),
                                    Some(Message::InstructionsHint),
                                    |s: &mut Screen| &mut s.agent.instructions,
                                ))
                                .child(field(
                                    k,
                                    Message::Model,
                                    &s.agent.model,
                                    None,
                                    s.error(Field::Model),
                                    Some(Message::ModelHint),
                                    |s: &mut Screen| &mut s.agent.model,
                                ))
                                .child(field(
                                    k,
                                    Message::BaseUrl,
                                    &s.agent.base,
                                    None,
                                    s.error(Field::Base),
                                    Some(Message::BaseUrlHint),
                                    |s: &mut Screen| {
                                        s.clear_field_error(Field::Base);

                                        &mut s.agent.base
                                    },
                                ))
                                .child(col().key("key-group").gap(space::SM).child(field_with(
                                    k,
                                    Message::ApiKey,
                                    &s.agent.key,
                                    Look {
                                        note: None,
                                        error: s.error(Field::Key),
                                        hint: None,
                                        secure: !s.reveal_key,
                                        reveal: s.reveal_key,
                                    },
                                    Some(eye(s, k)),
                                    |s: &mut Screen| &mut s.agent.key,
                                )))
                                .child(row().child(save(k))),
                        ),
                ),
        )
}

// Each field takes its own key from its label, so one form's fields never collide.
fn field_key(label: &Message) -> String {
    format!("field/{label:?}")
}

// The eye at the box's end: the value reads as dots until a person asks to see it.
fn eye(s: &Screen, k: &Kit) -> El {
    let (mark, name) = match s.reveal_key {
        true => (&rune_kit::glyphs::EYE_OFF, Message::HideKey),
        false => (&rune_kit::glyphs::EYE, Message::ShowKey),
    };

    row()
        .key("reveal-key")
        .role("button")
        .label(words::text(name).into_owned())
        .size(space::XL, space::XL)
        .center()
        .radius(k.radius.sm)
        .cursor(rune::Cursor::Pointer)
        .on_press(|s: &mut Screen, tx: &mut Tx| {
            s.reveal_key = !s.reveal_key;
            s.agent.key.set_revealed(s.reveal_key);
            tx.instant();
        })
        .child(icon(mark, theme::font::MD).color(k.c.text_muted))
}

// One field: its label over a box, with an optional note at the row's right end.
fn field(
    k: &Kit,
    label: Message,
    edit: &TextEdit,
    note: Option<Message>,
    error: Option<Message>,
    hint: Option<Message>,
    access: impl for<'b> Fn(&'b mut Screen) -> &'b mut TextEdit + 'static,
) -> El {
    field_with(
        k,
        label,
        edit,
        Look {
            note,
            error,
            hint,
            secure: false,
            reveal: false,
        },
        None,
        access,
    )
}

// What a field's box shows besides its words: a note, a refusal, a mask and a control.
#[derive(Clone, Default)]
struct Look {
    note: Option<Message>,
    error: Option<Message>,
    // The words a box shows while it holds nothing of its own.
    hint: Option<Message>,
    secure: bool,
    reveal: bool,
}

// The same box, with an optional control at its trailing end and an optional mask on its words.
fn field_with(
    k: &Kit,
    label: Message,
    edit: &TextEdit,
    look: Look,
    trailing: Option<El>,
    access: impl for<'b> Fn(&'b mut Screen) -> &'b mut TextEdit + 'static,
) -> El {
    let Look {
        note,
        error,
        hint,
        secure,
        reveal,
    } = look;
    let head = row()
        .key("field-head")
        .w_full()
        .h(space::XL)
        .items_center()
        .justify_between()
        .child(
            text(words::text(label.clone()).into_owned())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        );
    let head = match note {
        Some(note) => head.child(
            text(words::text(note).into_owned())
                .font(k.ty.small)
                .color(k.c.text_faint),
        ),
        None => head,
    };

    let mut box_el = row()
        .key("field-box")
        .w_full()
        .h(theme::space::XXXL)
        .px(space::MD)
        .items_center()
        .radius(k.radius.sm)
        .fill(k.c.bg_base);

    if error.is_some() {
        box_el = box_el.border(theme::stroke::HAIRLINE, k.c.danger.fg);
    }

    let words = field_input(k, label.clone(), edit, hint, secure, reveal, access);
    let box_el = match trailing {
        Some(trailing) => box_el.child(words).child(trailing),
        None => box_el.child(words),
    };
    let mut group = col()
        .key(field_key(&label))
        .w_full()
        .gap(space::SM)
        .child(head)
        .child(box_el);

    // The line stands under the box it is about, so the words name the box by standing there.
    if let Some(error) = error {
        group = group.child(
            text(words::text(error).into_owned())
                .key("field-error")
                .font(k.ty.small)
                .color(k.c.danger.fg),
        );
    }

    group
}

// The words of a single-line field, masked when the field is a secret.
fn field_input(
    k: &Kit,
    label: Message,
    edit: &TextEdit,
    hint: Option<Message>,
    secure: bool,
    reveal: bool,
    access: impl for<'b> Fn(&'b mut Screen) -> &'b mut TextEdit + 'static,
) -> El {
    let input = text_input(edit, k.ty.ui)
        .key("field-input")
        .label(words::text(label).into_owned())
        .grow(1.0)
        .shrink()
        .color(k.c.text_base)
        .caret(k.c.text_base, k.selection())
        .on_edit(access);
    let input = match hint {
        Some(hint) => input.placeholder(words::text(hint).into_owned(), k.c.text_faint),
        None => input,
    };

    match secure {
        // The mask is drawn by the element, so the reveal has to come after it.
        true => input.secure().revealed(reveal),
        false => input,
    }
}

// A field that holds more than one line: four rows tall, its words starting at its own top.
fn multiline(
    k: &Kit,
    label: Message,
    edit: &TextEdit,
    error: Option<Message>,
    hint: Option<Message>,
    access: impl for<'b> Fn(&'b mut Screen) -> &'b mut TextEdit + 'static,
) -> El {
    col()
        .key(field_key(&label))
        .w_full()
        .gap(space::SM)
        .child(
            row()
                .key("field-head")
                .w_full()
                .h(space::XL)
                .items_center()
                .child(
                    text(words::text(label.clone()).into_owned())
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base),
                ),
        )
        .child(
            col()
                .key("field-box")
                .w_full()
                .h(theme::space::XXXXL * 2.0)
                .radius(k.radius.sm)
                .fill(k.c.bg_base)
                .child(
                    TextArea::new(edit)
                        .plain()
                        .width(None)
                        .rows(4)
                        .label(words::text(label.clone()).into_owned())
                        .placeholder(match hint {
                            Some(hint) => words::text(hint).into_owned(),
                            None => String::new(),
                        })
                        .on_edit(access)
                        .build(k)
                        .key("field-input")
                        .grow(1.0),
                ),
        )
        .children(error.map(|error| {
            text(words::text(error).into_owned())
                .font(k.ty.small)
                .color(k.c.danger.fg)
        }))
}

fn save(k: &Kit) -> El {
    row()
        .key("save")
        .h(theme::space::XXXL)
        .px(space::MD)
        .center()
        .radius(k.radius.sm)
        .fill(k.c.bg_accent)
        .cursor(rune::Cursor::Pointer)
        // A refusal shows at once: an error is not a moment worth animating.
        .on_press(|s: &mut Screen, tx: &mut Tx| {
            s.save_agent();
            tx.instant();
        })
        .child(
            text(words::text(Message::Save).into_owned())
                .font(k.ty.ui_medium)
                .color(k.c.submit_fg),
        )
}
