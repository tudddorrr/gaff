use rune::{El, TextEdit, Tx, col, el, icon, row, text};
use rune_kit::{Dialog, Kit};

use crate::http::agent::Check as Asked;
use crate::http::connector::Check;
use crate::icons as marks;
use crate::screen::{Field, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};

use super::forms::{
    Look, Tone, button, console_link, effort_picker, eye, field, field_input, field_with,
    model_picker, multiline,
};

/// One layer of dialogs over the page: the agent form, and the connector's.
pub fn dialog(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
    agent_dialog(s, k, layer);
    connector_dialog(s, k, layer);
}

/// The form an agent's pencil opens, and the one Add agent opens under the subscription a person
/// chose: the name, the model, the effort its model lists, the instructions, the key and the
/// console it comes from. A new agent opens it too, so a name is never saved from memory.
fn agent_dialog(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
    let Some(form) = s.form.as_ref() else {
        return;
    };
    let provider = s.provider_name(&form.provider);
    let title = words::text(match form.id {
        None => Message::NewAgent {
            provider: provider.clone(),
        },
        Some(_) => Message::EditAgent {
            provider: provider.clone(),
        },
    })
    .into_owned();

    // A picker's list mounts after the dialog, so it stands over the form that opened it.
    let mut openings = Vec::new();
    let mut body = col()
        .key("agent-form")
        .w_full()
        .gap(space::LG)
        .child(field(
            k,
            Message::Name,
            &form.name,
            None,
            s.error(Field::Name),
            Some(Message::NameHint),
            |s: &mut Screen| {
                s.clear_field_error(Field::Name);

                &mut s.form.as_mut().expect("the form is open").name
            },
        ))
        .child(model_picker(s, k, &mut openings));

    // The effort stands only for a model with levels, and a model without them drops it.
    let efforts = s.efforts();

    if !efforts.is_empty() {
        body = body.child(effort_picker(s, k, &efforts, &mut openings));
    }

    body = body.child(multiline(
        k,
        Message::Instructions,
        &form.instructions,
        None,
        Some(Message::InstructionsHint),
        |s: &mut Screen| &mut s.form.as_mut().expect("the form is open").instructions,
    ));

    let mut keys = col()
        .key("key-group")
        .w_full()
        .gap(space::SM)
        .child(field_with(
            k,
            Message::ApiKey,
            &form.key,
            Look {
                note: None,
                error: s.error(Field::Key),
                hint: None,
                secure: !form.reveal,
                reveal: form.reveal,
            },
            Some(eye(
                k,
                form.reveal,
                Message::ShowKey,
                Message::HideKey,
                |s, tx| {
                    if let Some(form) = s.form.as_mut() {
                        form.reveal = !form.reveal;
                        form.key.set_revealed(form.reveal);
                    }

                    tx.instant();
                },
            )),
            |s: &mut Screen| {
                s.clear_field_error(Field::Key);

                &mut s.form.as_mut().expect("the form is open").key
            },
        ));

    // The console the key comes from, so a person never has to know a url.
    if let Some(console) = s.console(&form.provider) {
        keys = keys.child(console_link(k, &console));
    }

    body = body.child(keys);

    // What the check answered, standing under the key it was about.
    match &form.result {
        Some(Asked::Ok) => {
            body = body.child(
                text(words::text(Message::Checked).into_owned())
                    .key("agent-result")
                    .font(k.ty.small)
                    .color(k.c.success.fg),
            );
        }
        Some(Asked::Refused { status }) => {
            body = body.child(
                text(
                    words::text(Message::Refused {
                        who: provider.clone(),
                        status: status.clone(),
                    })
                    .into_owned(),
                )
                .key("agent-result")
                .font(k.ty.small)
                .color(k.c.danger.fg),
            );
        }
        Some(Asked::Unreachable) => {
            body = body.child(
                text(
                    words::text(Message::Silent {
                        who: provider.clone(),
                    })
                    .into_owned(),
                )
                .key("agent-result")
                .font(k.ty.small)
                .color(k.c.danger.fg),
            );
        }
        None => {}
    }

    if form.checking {
        body = body.child(
            text(words::text(Message::Checking).into_owned())
                .key("agent-result")
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }

    let foot = dialog_foot(
        k,
        "agent",
        |s: &mut Screen, _| s.check_agent(),
        |s: &mut Screen, _| s.close_form(),
        |s: &mut Screen, _| s.save_agent(),
    );
    let mut own = Vec::new();

    form_dialog(
        k,
        &mut own,
        "agent-dialog",
        title,
        |s: &mut Screen| s.close_form(),
        body,
        foot,
    );

    layer.extend(own);
    layer.extend(openings);
}

// The foot of a form dialog: the check that runs before anything is saved, then Cancel and Save.
fn dialog_foot(
    k: &Kit,
    prefix: &str,
    check: impl Fn(&mut Screen, &mut Tx) + 'static,
    cancel: impl Fn(&mut Screen, &mut Tx) + 'static,
    save: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    row()
        .key("dialog-foot")
        .w_full()
        .gap(space::SM)
        .items_center()
        .child(button(
            k,
            &format!("check-{prefix}"),
            Message::Check,
            Tone::Neutral,
            check,
        ))
        .child(el().grow(1.0))
        .child(button(
            k,
            &format!("cancel-{prefix}"),
            Message::Cancel,
            Tone::Neutral,
            cancel,
        ))
        .child(button(
            k,
            &format!("save-{prefix}"),
            Message::Save,
            Tone::Primary,
            save,
        ))
}

// Every form dialog stands the same way: as tall as the form it holds, with the title and the
// foot pinned and the body scrolling under them, so a window too short for the form cuts no box.
fn form_dialog(
    k: &Kit,
    layer: &mut Vec<El>,
    key: &str,
    title: String,
    close: impl Fn(&mut Screen) + Clone + 'static,
    body: El,
    foot: El,
) {
    Dialog::new(key, title)
        .open(true)
        .fit()
        .width(theme::FORM_DIALOG)
        .body_padded(true)
        .body_scrollable(true)
        .footer(foot)
        .on_close(close)
        .child(body)
        .build(k, layer);
}

/// The dialog a connector's pencil opens: the name, the service's boxes, what a check answered,
/// and the three buttons. A new connector opens it too, so a row is never saved from memory.
fn connector_dialog(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
    let Some(edit) = s.edit.as_ref() else {
        return;
    };
    let title = words::text(match edit.name.text.trim().is_empty() {
        true => Message::NewConnector {
            service: edit.service.clone(),
        },
        false => Message::EditConnector {
            service: edit.service.clone(),
        },
    })
    .into_owned();

    let foot = dialog_foot(
        k,
        "connector",
        |s: &mut Screen, _| s.check_edit(),
        |s: &mut Screen, _| s.cancel_edit(),
        |s: &mut Screen, _| s.save_edit(),
    );

    let mut body = col()
        .key("connector-dialog")
        .w_full()
        .gap(space::LG)
        .child(field(
            k,
            Message::Name,
            &edit.name,
            None,
            match edit.unnamed {
                true => Some(Message::Required),
                false => None,
            },
            None,
            |s: &mut Screen| {
                if let Some(open) = s.edit.as_mut() {
                    open.unnamed = false;
                }

                &mut s.edit.as_mut().expect("the dialog is open").name
            },
        ));

    // The steps are the service's own: each says what to do, links to the page that does it, and
    // stands the box it fills under itself.
    for (number, step) in edit.steps.iter().enumerate() {
        let mut said = col()
            .key(format!("step/{number}"))
            .w_full()
            .gap(space::SM)
            .child(
                text(
                    words::text(Message::Step {
                        number: number + 1,
                        title: step.title.clone(),
                    })
                    .into_owned(),
                )
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
            );

        if let Some(sentence) = &step.body {
            said = said.child(
                text(words::text(Message::Field(sentence.clone())).into_owned())
                    .w_full()
                    .wrap()
                    .font(k.ty.ui)
                    .color(k.c.text_muted),
            );
        }

        if let Some(link) = &step.link {
            said = said.child(step_link(k, &link.label, &link.href));
        }

        if let Some(name) = &step.field
            && let Some(at) = edit
                .boxes
                .iter()
                .position(|box_of| box_of.field.name == *name)
        {
            let box_of = &edit.boxes[at];
            let revealed = box_of.edit.is_revealed();
            let refusal = match &edit.result {
                Some(Check::Refused {
                    status,
                    field: Some(named),
                }) if named == name => Some(
                    words::text(Message::Refused {
                        who: edit.service.clone(),
                        status: status.clone(),
                    })
                    .into_owned(),
                ),
                _ => None,
            };

            said = said.child(input_box(
                k,
                Message::Field(box_of.field.label.clone()),
                &box_of.edit,
                box_of.field.secret,
                revealed,
                match box_of.field.secret {
                    true => Some(eye(
                        k,
                        revealed,
                        Message::ShowKey,
                        Message::HideKey,
                        move |s: &mut Screen, tx: &mut Tx| {
                            if let Some(open) = s.edit.as_mut()
                                && let Some(box_of) = open.boxes.get_mut(at)
                            {
                                box_of.edit.set_revealed(!box_of.edit.is_revealed());
                            }

                            tx.instant();
                        },
                    )),
                    false => None,
                },
                at,
            ));

            // The line about a box stands under that box, and goes when the box is edited under it.
            if let Some(said_line) = refusal {
                said = said.child(
                    text(said_line)
                        .key("step-refusal")
                        .font(k.ty.small)
                        .color(k.c.danger.fg),
                );
            }
        }

        body = body.child(said);
    }

    // What the check answered when it named no box, and the line a check that never got there says.
    match &edit.result {
        Some(Check::Ok) => {
            body = body.child(
                text(words::text(Message::Checked).into_owned())
                    .key("dialog-result")
                    .font(k.ty.small)
                    .color(k.c.success.fg),
            );
        }
        Some(Check::Refused { status, field }) => {
            if field.is_none() {
                body = body.child(
                    text(
                        words::text(Message::Refused {
                            who: edit.service.clone(),
                            status: status.clone(),
                        })
                        .into_owned(),
                    )
                    .key("dialog-result")
                    .font(k.ty.small)
                    .color(k.c.danger.fg),
                );
            }
        }
        Some(Check::Unreachable) => {
            body = body.child(
                text(
                    words::text(Message::Silent {
                        who: edit.service.clone(),
                    })
                    .into_owned(),
                )
                .key("dialog-result")
                .font(k.ty.small)
                .color(k.c.danger.fg),
            );
        }
        None => {}
    }

    if edit.checking {
        body = body.child(
            text(words::text(Message::Checking).into_owned())
                .key("dialog-result")
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }

    form_dialog(
        k,
        layer,
        "connector-dialog",
        title,
        |s: &mut Screen| s.cancel_edit(),
        body,
        foot,
    );
}

/// A step's link: the words, then the mark that says a press leaves the app. A link that names a
/// box still empty says which one to fill and opens nothing.
fn step_link(k: &Kit, label: &str, href: &str) -> El {
    let href = href.to_string();

    row()
        .key("step-link")
        .role("button")
        .label(words::text(Message::Field(label.to_string())).into_owned())
        .gap(space::XS)
        .items_center()
        .cursor(rune::Cursor::Pointer)
        .on_press(move |s: &mut Screen, tx: &mut Tx| {
            match s.link(&href) {
                Some(url) => {
                    let _ = tx.open_url(&url);
                }
                None => s.need_api_key(),
            }

            tx.instant();
        })
        .child(
            text(words::text(Message::Field(label.to_string())).into_owned())
                .font(k.ty.ui)
                .color(k.c.text_accent),
        )
        .child(
            icon(&marks::EXTERNAL, theme::font::SM)
                .color(k.c.text_accent)
                .a11y_hidden(),
        )
}

/// The box a step fills: no label row, because the step over it says what it is.
fn input_box(
    k: &Kit,
    label: Message,
    edit: &TextEdit,
    secret: bool,
    revealed: bool,
    trailing: Option<El>,
    at: usize,
) -> El {
    let input = field_input(
        k,
        label,
        edit,
        None,
        secret && !revealed,
        revealed,
        move |s| {
            let open = s.edit.as_mut().expect("the dialog is open");

            // The line reports the last check, so it goes when a box changes under it.
            open.result = None;

            &mut open
                .boxes
                .get_mut(at)
                .expect("the box the field was drawn from")
                .edit
        },
    );

    let mut box_el = row()
        .key("field-box")
        .w_full()
        .h(theme::space::XXXL)
        .px(space::MD)
        // Air before a control at the box's end, so a long value never runs into the eye.
        .gap(space::SM)
        .items_center()
        .radius(k.radius.sm)
        .fill(k.c.bg_base)
        .child(input);

    if let Some(trailing) = trailing {
        box_el = box_el.child(trailing);
    }

    box_el
}
