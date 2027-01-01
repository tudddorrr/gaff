use rune::{El, Tx, col, el, row, text};
use rune_kit::{Dialog, Kit};

use crate::http::agent::Check as Asked;
use crate::http::connector::Check;
use crate::screen::{Field, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};

use super::forms::{
    DIALOG_PAD, Look, Tone, button, button_state, console_link, effort_picker, eye, field,
    field_with, model_picker, multiline,
};

/// One layer of dialogs over the page: the agent form, and the connector's.
pub fn dialog(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
    agent_dialog(s, k, layer);
    connector_dialog(s, k, layer);
}

enum Outcome<'a> {
    Ok,
    Refused(&'a str),
    Unreachable,
}

/// What a check answered, and the line it draws under the form. A check still running says so.
fn show_outcome(
    mut body: El,
    k: &Kit,
    key: &str,
    who: &str,
    result: Option<Outcome<'_>>,
    checking: bool,
) -> El {
    if let Some(result) = result {
        let (message, color) = match result {
            Outcome::Ok => (Message::Checked, k.c.success.fg),
            Outcome::Refused(status) => (
                Message::Refused {
                    who: who.to_string(),
                    status: status.to_string(),
                },
                k.c.danger.fg,
            ),
            Outcome::Unreachable => (
                Message::Silent {
                    who: who.to_string(),
                },
                k.c.danger.fg,
            ),
        };

        body = body.child(
            text(words::text(message).into_owned())
                .key(key)
                .font(k.ty.small)
                .color(color),
        );
    }

    if checking {
        body = body.child(
            text(words::text(Message::Checking).into_owned())
                .key(key)
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }

    body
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
            "field-name",
            Message::Name,
            &form.name,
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
        "field-instructions",
        Message::Instructions,
        &form.instructions,
        Some(Message::InstructionsHint),
        |s: &mut Screen| &mut s.form.as_mut().expect("the form is open").instructions,
    ));

    let mut keys = col()
        .key("key-group")
        .w_full()
        .gap(space::SM)
        .child(field_with(
            k,
            "field-api-key",
            Message::ApiKey,
            &form.key,
            Look {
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
    let result = match &form.result {
        Some(Asked::Ok) => Some(Outcome::Ok),
        Some(Asked::Refused { status }) => Some(Outcome::Refused(status.as_str())),
        Some(Asked::Unreachable) => Some(Outcome::Unreachable),
        None => None,
    };
    body = show_outcome(body, k, "agent-result", &provider, result, form.checking);

    let foot = dialog_foot(
        k,
        "agent",
        |s: &mut Screen, _| s.check_agent(),
        |s: &mut Screen, _| s.close_form(),
        |s: &mut Screen, _| s.save_agent(),
    );
    form_dialog(
        k,
        layer,
        "agent-dialog",
        title,
        |s: &mut Screen| s.close_form(),
        body,
        foot,
    );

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
    let mut dialog_kit = k.clone();
    let base = k
        .metrics
        .dialog
        .unwrap_or_else(|| rune_kit::DialogMetrics::kit(k));
    dialog_kit.metrics.dialog = Some(rune_kit::DialogMetrics {
        padding: DIALOG_PAD,
        ..base
    });

    Dialog::new(key, title)
        .open(true)
        .click_outside(false)
        .fit()
        .width(theme::FORM_DIALOG)
        .body_padded(true)
        .body_scrollable(true)
        .footer(foot)
        .on_close(close)
        .child(body)
        .build(&dialog_kit, layer);
}

/// The dialog a connector's pencil opens: the name, the service's own boxes, the Connect press,
/// and the line its answer stands in. Save stands shut until Connect finishes.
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

    let foot = row()
        .key("dialog-foot")
        .w_full()
        .gap(space::SM)
        .items_center()
        .child(el().grow(1.0))
        .child(button(
            k,
            "cancel-connector",
            Message::Cancel,
            Tone::Neutral,
            |s: &mut Screen, _| s.cancel_edit(),
        ))
        .child(button_state(
            k,
            "save-connector",
            Message::Save,
            Tone::Primary,
            !edit.connected,
            |s: &mut Screen, _| s.save_edit(),
        ));

    let mut body = col()
        .key("connector-dialog")
        .w_full()
        .gap(space::LG)
        .child(field(
            k,
            "field-name",
            Message::Name,
            &edit.name,
            match edit.unnamed {
                true => Some(Message::Required),
                false => None,
            },
            Some(Message::Field(edit.placeholder.clone())),
            |s: &mut Screen| {
                if let Some(open) = s.edit.as_mut() {
                    open.unnamed = false;
                }

                &mut s.edit.as_mut().expect("the dialog is open").name
            },
        ));

    // The service's own boxes: a custom server asks for its address.
    for (at, box_of) in edit.boxes.iter().enumerate() {
        let revealed = box_of.edit.is_revealed();
        let error = match &edit.result {
            Some(Check::Refused {
                status,
                field: Some(named),
                ..
            }) if *named == box_of.field.name => Some(match status.as_str() {
                "0" => Message::BadAddress,
                _ => Message::Answered {
                    who: edit.service.clone(),
                    status: status.clone(),
                },
            }),
            _ => None,
        };

        let hint = match box_of.field.placeholder.is_empty() {
            true => None,
            false => Some(Message::Field(box_of.field.placeholder.clone())),
        };

        body = body.child(field_with(
            k,
            &format!("field-{}", box_of.field.name),
            Message::Field(box_of.field.label.clone()),
            &box_of.edit,
            Look {
                error,
                hint,
                secure: box_of.field.secret && !revealed,
                reveal: revealed,
            },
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
            move |s: &mut Screen| {
                let open = s.edit.as_mut().expect("the dialog is open");

                // The line reports the last Connect, so it goes when a box changes under it.
                open.result = None;

                &mut open
                    .boxes
                    .get_mut(at)
                    .expect("the box the field was drawn from")
                    .edit
            },
        ));
    }

    // A server that wants a token gets its box, which stands from the moment Connect learns the
    // server wants one, so the dialog never asks the person to pick an auth kind.
    if edit.wants_token {
        let revealed = edit.token.is_revealed();
        let error = match &edit.result {
            Some(Check::Refused {
                status,
                field: Some(named),
                ..
            }) if named == "token" => Some(match status.is_empty() {
                true => Message::Required,
                false => Message::TokenRefused {
                    who: edit.service.clone(),
                    status: status.clone(),
                },
            }),
            _ => None,
        };

        body = body.child(field_with(
            k,
            "field-token",
            Message::Token,
            &edit.token,
            Look {
                error,
                hint: None,
                secure: !revealed,
                reveal: revealed,
            },
            Some(eye(
                k,
                revealed,
                Message::ShowKey,
                Message::HideKey,
                |s, tx| {
                    if let Some(open) = s.edit.as_mut() {
                        let shown = !open.token.is_revealed();

                        open.token.set_revealed(shown);
                    }

                    tx.instant();
                },
            )),
            |s: &mut Screen| {
                let open = s.edit.as_mut().expect("the dialog is open");

                open.result = None;

                &mut open.token
            },
        ));
    }

    body = body.child(button_state(
        k,
        "connect-connector",
        Message::Connect,
        Tone::Neutral,
        edit.connecting,
        |s: &mut Screen, _| s.connect_edit(),
    ));

    // What Connect answered, when the line belongs to no box of its own.
    let said = match &edit.result {
        Some(Check::Ok) => Some((Message::Connected, k.c.success.fg, "dialog-result")),
        Some(Check::Refused {
            status,
            field: None,
            reconnect: false,
        }) => Some((
            Message::Answered {
                who: edit.service.clone(),
                status: status.clone(),
            },
            k.c.danger.fg,
            "dialog-result",
        )),
        Some(Check::Refused {
            reconnect: true, ..
        }) => Some((Message::Reconnect, k.c.danger.fg, "dialog-reconnect")),
        Some(Check::Unreachable) => Some((
            Message::Silent {
                who: edit.service.clone(),
            },
            k.c.danger.fg,
            "dialog-result",
        )),
        _ => None,
    };

    if let Some((message, color, key)) = said {
        body = body.child(
            text(words::text(message).into_owned())
                .key(key)
                .font(k.ty.small)
                .color(color),
        );
    }

    if edit.connecting {
        body = body.child(
            text(words::text(Message::WaitingToConnect).into_owned())
                .key("dialog-connecting")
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
