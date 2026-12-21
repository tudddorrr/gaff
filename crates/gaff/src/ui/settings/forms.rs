use rune::{El, TextEdit, Tx, col, icon, row, text, text_input};
use rune_kit::{
    Button, ButtonVariant, Combobox, ComboboxOption, ControlSize, Kit, Menu, MenuItem, TextArea,
};

use crate::icons as marks;
use crate::screen::{Field, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};

// A mark that acts on the row it stands in: no fill until the pointer finds it.
pub(super) fn mark_button(
    k: &Kit,
    key: &str,
    mark: &'static rune::Icon,
    label: Message,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(words::text(label).into_owned())
        .size(theme::space::XXL, theme::space::XXL)
        .center()
        .radius(k.radius.sm)
        .cursor(rune::Cursor::Pointer)
        .on_press(press)
        .child(icon(mark, theme::font::MD).color(k.c.text_muted))
}

// The width a box takes inside a dialog: the form's column, less the padding the kit's dialog
// keeps either side of it.
fn box_width() -> f32 {
    theme::FORM_DIALOG - space::LG * 2.0
}

// A labelled box that opens a list: the label over the box, the box, then what the box owes a
// person under it.
fn picker(k: &Kit, label: Message, box_of: El, line: Option<El>) -> El {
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
                    text(words::text(label).into_owned())
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base),
                ),
        )
        .child(box_of)
        .children(line)
}

// The box a picker draws while its list stands shut. A box that holds nothing of its own faints,
// so a person reads it as the prompt it is.
fn picker_box(k: &Kit, value: &str, empty: bool) -> El {
    row()
        .key("picker-box")
        .w_full()
        .h(theme::space::XXXL)
        .pl(space::MD)
        .pr(space::XS)
        .gap(space::XS)
        .items_center()
        .radius(k.radius.sm)
        .fill(k.c.bg_base)
        .child(
            text(value.to_string())
                .grow(1.0)
                .shrink()
                .truncate()
                .font(k.ty.ui)
                .color(match empty {
                    true => k.c.text_faint,
                    false => k.c.text_base,
                }),
        )
        .child(
            row()
                .key("picker-caret")
                .size(theme::space::XXL, theme::space::XXL)
                .center()
                .child(icon(k.glyph.chevron_down, theme::font::MD).color(k.c.text_muted)),
        )
}

// The model's own line: what it says when it stands empty, or when the list never arrived.
fn model_line(s: &Screen, k: &Kit) -> Option<El> {
    // An answer that has not landed yet is not a refusal: the line stands only for a read that failed.
    match (
        s.error(Field::Model),
        s.models_unread && s.models.is_empty(),
    ) {
        (Some(error), _) => Some(
            text(words::text(error).into_owned())
                .key("field-error")
                .font(k.ty.small)
                .color(k.c.danger.fg),
        ),
        (None, true) => Some(
            text(words::text(Message::ModelsUnread).into_owned())
                .key("field-note")
                .w_full()
                .wrap()
                .font(k.ty.small)
                .color(k.c.text_muted),
        ),
        (None, false) => None,
    }
}

// The models the subscription offers, by name, searched as a person types. The catalog is read
// when the form opens, so a window with no network still offers the last list it kept.
pub(super) fn model_picker(s: &Screen, k: &Kit, openings: &mut Vec<El>) -> El {
    let form = s.form.as_ref().expect("the form is open");
    let chosen = s.model_name(&form.model);
    let empty = form.model.trim().is_empty();
    let label = match empty {
        true => words::text(Message::ChooseModel).into_owned(),
        false => chosen,
    };

    let trigger = picker_builder(s)
        .trigger(picker_box(k, &label, empty))
        .build_trigger(k);

    picker_builder(s).build_overlay(k, openings);

    picker(k, Message::Model, trigger, model_line(s, k))
}

// The same picker twice: once for the box the form holds, once for the list that stands over it.
fn picker_builder(s: &Screen) -> Combobox<Screen> {
    let options: Vec<ComboboxOption> = s
        .models
        .iter()
        .map(|model| ComboboxOption::new(model.id.clone(), model.name.clone()))
        .collect();
    let state = &s.form.as_ref().expect("the form is open").model_pick;

    Combobox::new("model-pick", state, &options, |s: &mut Screen| {
        &mut s.form.as_mut().expect("the form is open").model_pick
    })
    .label(words::text(Message::Model).into_owned())
    .placeholder(words::text(Message::ChooseModel).into_owned())
    .search_placeholder(words::text(Message::SearchModels).into_owned())
    .search_label(words::text(Message::SearchModels).into_owned())
    .empty_message(words::text(Message::NoMatch).into_owned())
    .menu_width(box_width())
    .fill()
    .on_choose(|s: &mut Screen, id: &str, _| s.pick_model(id))
}

// The levels the chosen model reasons at, under the box that chose it. A model with no levels
// never draws one.
pub(super) fn effort_picker(s: &Screen, k: &Kit, efforts: &[String], openings: &mut Vec<El>) -> El {
    let form = s.form.as_ref().expect("the form is open");
    let label = match form.effort.trim().is_empty() {
        true => words::text(Message::ModelDefault).into_owned(),
        false => words::text(Message::Level(form.effort.clone())).into_owned(),
    };

    // The app sets whether a menu is open, so the box carries its own press. The anchor it hangs
    // from carries no width, so the box takes the form's.
    let box_of = picker_box(k, &label, false).on_press(|s: &mut Screen, tx: &mut Tx| {
        s.open_effort(true);
        tx.instant();
    });
    let trigger = effort_menu(s, k, efforts)
        .trigger(box_of)
        .build_trigger(k)
        .w_full();

    effort_menu(s, k, efforts).build_overlay(k, openings);

    picker(k, Message::Effort, trigger, None)
}

// The effort's list, and the same list mounted over the form.
fn effort_menu(s: &Screen, k: &Kit, efforts: &[String]) -> Menu {
    let form = s.form.as_ref().expect("the form is open");
    let mut menu = Menu::new("effort-pick")
        .label(words::text(Message::Effort).into_owned())
        .open(form.effort_open)
        // A list stands as wide as the box it came from, so it looks like that box opened.
        .min_width(box_width())
        .max_width(box_width())
        .padding(space::SM)
        // The list stands over the form, so it takes a fill of its own rather than reading through.
        .surface_fill(k.c.bg_base)
        .on_close(|s: &mut Screen| s.open_effort(false));

    // The model's own default stands first. The catalog lists the levels a model takes, not the
    // one it takes when none is asked for.
    menu = menu.item(
        MenuItem::new(words::text(Message::ModelDefault).into_owned())
            .checked(form.effort.trim().is_empty())
            .on_select(|s: &mut Screen| s.pick_effort(None)),
    );

    for level in efforts {
        let chosen = *level == form.effort;
        let picked = level.clone();

        menu = menu.item(
            MenuItem::new(words::text(Message::Level(level.clone())).into_owned())
                .checked(chosen)
                .on_select(move |s: &mut Screen| s.pick_effort(Some(picked.clone()))),
        );
    }

    menu
}

// The page a person makes a key on. A press leaves the app, and the mark at its end shows so.
pub(super) fn console_link(k: &Kit, href: &str) -> El {
    let href = href.to_string();
    let label = words::text(Message::Console).into_owned();

    row()
        .key("console-link")
        .role("button")
        .label(label.clone())
        .gap(space::XS)
        .items_center()
        .cursor(rune::Cursor::Pointer)
        .on_press(move |_s: &mut Screen, tx: &mut Tx| {
            let _ = tx.open_url(&href);
            tx.instant();
        })
        .child(text(label).font(k.ty.ui).color(k.c.text_accent))
        .child(
            icon(&marks::EXTERNAL, theme::font::SM)
                .color(k.c.text_accent)
                .a11y_hidden(),
        )
}

pub(super) fn eye(
    k: &Kit,
    revealed: bool,
    show: Message,
    hide: Message,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    let (mark, name) = match revealed {
        true => (&rune_kit::glyphs::EYE_OFF, hide),
        false => (&rune_kit::glyphs::EYE, show),
    };

    row()
        .key("reveal-key")
        .role("button")
        .label(words::text(name).into_owned())
        .size(space::XL, space::XL)
        .center()
        .radius(k.radius.sm)
        .cursor(rune::Cursor::Pointer)
        .on_press(press)
        .child(icon(mark, theme::font::MD).color(k.c.text_muted))
}

// Each field takes its own key from its label, so one form's fields never collide.
fn field_key(label: &Message) -> String {
    format!("field/{label:?}")
}

// One field: its label over a box, with an optional note at the row's right end.
pub(super) fn field(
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
pub(super) struct Look {
    pub(super) note: Option<Message>,
    pub(super) error: Option<Message>,
    // The words a box shows while it holds nothing of its own.
    pub(super) hint: Option<Message>,
    pub(super) secure: bool,
    pub(super) reveal: bool,
}

// The same box, with an optional control at its trailing end and an optional mask on its words.
pub(super) fn field_with(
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
        // Air before a control at the box's end, so a long value never runs into the eye.
        .gap(space::SM)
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
pub(super) fn field_input(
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
        // A field is one line, so a long key scrolls under the eye instead of growing the box.
        .single_line()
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
pub(super) fn multiline(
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

/// A button that submits something takes the accent. One that steps aside sits on the card.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tone {
    Primary,
    Neutral,
}

// The kit's own button, so a press has hover, a pressed fill, a focus ring and answers Return.
// The design draws it one row tall with 12 either side, which no kit size gives, so the box is set
// after the build and the states stay the kit's.
pub(super) fn button(
    k: &Kit,
    key: &str,
    label: Message,
    tone: Tone,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    let variant = match tone {
        Tone::Primary => ButtonVariant::Submit,
        Tone::Neutral => ButtonVariant::Neutral,
    };

    Button::new(words::text(label).into_owned())
        .variant(variant)
        .control_size(ControlSize::Regular)
        // A refusal shows at once: an error is not a moment worth animating.
        .on_press(move |s: &mut Screen, tx: &mut Tx| {
            press(s, tx);
            tx.instant();
        })
        .build(k)
        .h(theme::space::XXXL)
        .px(space::MD)
        .radius(k.radius.sm)
        .key(key)
}
