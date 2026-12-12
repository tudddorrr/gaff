use rune::{El, TextEdit, Tx, col, el, icon, row, text, text_input};
use rune_kit::shell::SidebarRow;
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, TextArea};

use crate::http::connector::{self, Check};
use crate::icons as marks;
use crate::screen::{Field, Page, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};
use crate::ui::topbar;

/// The settings page holds the window: a bar with the way back, a rail of pages, one column of
/// fields.
pub fn screen(s: &Screen, k: &Kit, insets: rune::ChromeInsets) -> El {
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
                .child(rail(s, k))
                .child(
                    row()
                        .key("settings-page-body")
                        .grow(1.0)
                        .min_w(0.0)
                        .justify_center()
                        .child(column(s, k)),
                ),
        )
}

// The rail names every page: a mark, then the name, and the page in force takes the selected fill.
fn rail(s: &Screen, k: &Kit) -> El {
    let mut rail = col()
        .key("settings-rail")
        .w(theme::SIDEBAR)
        .h_full()
        .shrink()
        .padding(space::SM)
        .border_sides([0.0, theme::stroke::HAIRLINE, 0.0, 0.0], k.c.border_base);

    for (page, mark, name, key) in [
        (
            Page::Agents,
            &marks::AGENTS,
            Message::Agents,
            "settings-page",
        ),
        (
            Page::Connectors,
            &marks::CONNECTORS,
            Message::Connectors,
            "settings-page-connectors",
        ),
    ] {
        rail = rail.child(
            SidebarRow::new(words::text(name).into_owned())
                .icon(mark)
                .height(theme::ROW_HEIGHT)
                .selected(s.page == page)
                .on_select(move |s: &mut Screen, tx: &mut Tx| {
                    s.show_page(page);
                    tx.instant();
                })
                .build(k)
                .key(key),
        );
    }

    rail
}

fn column(s: &Screen, k: &Kit) -> El {
    let column = col()
        .key("settings-column")
        .w_full()
        // A column wide enough for a sentence in a field.
        .max_w(theme::FORM)
        .pt(space::XXL)
        .pb(space::XXL)
        .gap(space::XXL);

    match s.page {
        Page::Agents => column.child(agent(s, k)),
        Page::Connectors => column.child(connectors(s, k)),
    }
}

fn agent(s: &Screen, k: &Kit) -> El {
    col()
        .key("agent-form")
        .w_full()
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
            Some(eye(
                k,
                s.reveal_key,
                Message::ShowKey,
                Message::HideKey,
                |s, tx| {
                    s.reveal_key = !s.reveal_key;
                    s.agent.key.set_revealed(s.reveal_key);
                    tx.instant();
                },
            )),
            |s: &mut Screen| &mut s.agent.key,
        )))
        .child(row().child(save(k)))
}

// The page: the Add connector button at its head, then one group per service that holds a row.
fn connectors(s: &Screen, k: &Kit) -> El {
    let mut groups = col().key("connector-groups").w_full().gap(space::XXXL);
    let page = col()
        .key("connector-page")
        .w_full()
        .gap(space::XXL)
        .child(top(k));

    if s.connectors.is_empty() {
        return page.child(row().grow(1.0).child(empty(k)));
    }

    for service in s.services() {
        let rows = s.connectors_of(&service.id);

        if rows.is_empty() {
            continue;
        }

        let mut group = col()
            .key(format!("group/{}", service.label))
            .w_full()
            .gap(space::SM)
            .child(
                row()
                    .key("group-head")
                    .w_full()
                    .h(theme::ROW_HEIGHT)
                    .px(space::SM)
                    .items_center()
                    .child(
                        text(service.label.clone())
                            .font(rune::TextStyle {
                                weight: 600.0,
                                ..k.ty.ui
                            })
                            .color(k.c.text_base),
                    ),
            );
        let mut listed = col().key("group-rows").w_full().gap(space::XS);

        for connector in rows {
            listed = listed.child(connector_row(k, connector));
        }

        group = group.child(listed);
        groups = groups.child(group);
    }

    page.child(groups)
}

// The page's own bar: the one button that starts a row, at its trailing edge.
fn top(k: &Kit) -> El {
    row()
        .key("connector-top")
        .w_full()
        .h(theme::space::XXXL)
        .px(space::SM)
        .justify_end()
        .child(row().child(button(
            k,
            "add-connector",
            Message::AddConnector,
            Tone::Primary,
            |s: &mut Screen, _| s.start_adding(),
        )))
}

// One account: the service's mark in its tile, the name, then the two marks that act on it.
fn connector_row(k: &Kit, connector: &connector::Connector) -> El {
    let edit = connector.id.clone();
    let remove = connector.id.clone();
    let mark = marks::service(connector.source.as_str());

    row()
        .key(format!("connector/{}", connector.id))
        .w_full()
        .h(theme::space::XXXL)
        .px(space::SM)
        .gap(space::MD)
        .items_center()
        .radius(k.radius.sm)
        // The row takes the kit's hover fill, so the pointer finds the row it will act on.
        .hover_fill(k.c.hover)
        .child(
            row()
                .key("connector-tile")
                .size(theme::ROW_HEIGHT - space::XS, theme::ROW_HEIGHT - space::XS)
                .center()
                .radius(k.radius.sm)
                .fill(k.c.bg_base)
                .child(icon(mark, theme::font::SM).color(k.c.text_muted)),
        )
        .child(
            text(connector.name.clone())
                .grow(1.0)
                .shrink()
                .font(k.ty.ui)
                .color(k.c.text_base),
        )
        .child(
            row()
                .key("connector-acts")
                .items_center()
                .gap(space::XS)
                .child(mark_button(
                    k,
                    "edit",
                    &marks::PENCIL,
                    Message::Edit,
                    move |s: &mut Screen, tx: &mut Tx| {
                        s.open_edit(&edit);
                        tx.instant();
                    },
                ))
                .child(mark_button(
                    k,
                    "remove",
                    &marks::TRASH,
                    Message::Remove,
                    move |s: &mut Screen, tx: &mut Tx| {
                        s.ask_remove_connector(remove.clone());
                        tx.instant();
                    },
                )),
        )
}

// A mark that acts on the row it stands in: no fill until the pointer finds it.
fn mark_button(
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

// A device with no row yet: what a connector does. Add connector stands at the page's edge above.
fn empty(k: &Kit) -> El {
    col()
        .key("connector-empty")
        .w_full()
        .grow(1.0)
        .items_center()
        .justify_center()
        .gap(space::SM)
        .child(
            text(words::text(Message::NoConnectorsYet).into_owned())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(
            text(words::text(Message::ConnectorsEmpty).into_owned())
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .wrap()
                .w_full()
                .max_w(theme::MENU * 2.0)
                .align(rune::Align::Center),
        )
}

/// The services a row can be added for, under the button that opened them. A press outside closes
/// the menu, and so does a choice.
pub fn menu(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
    if !s.adding {
        return;
    }

    let mut panel = col()
        .key("connector-menu")
        .w(theme::MENU)
        .padding(space::SM)
        .gap(space::XXS)
        .radius(k.radius.lg)
        .border(theme::stroke::HAIRLINE, k.c.border_base)
        .fill(k.c.bg_base);

    for service in s.services() {
        let source = service.id;
        let label = service.label.clone();

        panel = panel.child(
            row()
                .key(format!("menu/{}", label))
                .w_full()
                .h(theme::ROW_HEIGHT)
                .px(space::SM)
                .gap(space::SM)
                .items_center()
                .radius(k.radius.sm)
                .hover_fill(k.c.hover)
                .cursor(rune::Cursor::Pointer)
                .on_press(move |s: &mut Screen, tx: &mut Tx| {
                    s.add_connector(source);
                    tx.instant();
                })
                .child(icon(marks::service(source.as_str()), theme::font::SM).color(k.c.text_muted))
                .child(text(label).font(k.ty.ui).color(k.c.text_base)),
        );
    }

    // Pinned to the window's corner, like the palette, and held to the page's right edge by the
    // column's own width, so the menu hangs under the button on any window size.
    layer.push(
        // The layer catches a press outside the menu. It is named for that, or a pressable box the
        // size of the window would take its name from the one row inside it.
        row()
            .key("menu-layer")
            .label(words::text(Message::Dismiss).into_owned())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .justify_center()
            .items_start()
            // The page starts after the rail, so the menu's column does too, or it hangs left of
            // the button that opened it.
            .pl(theme::SIDEBAR)
            .pt(theme::TOPBAR + space::XXL + theme::space::XXXL + space::SM)
            .on_press(|s: &mut Screen, tx: &mut Tx| {
                s.stop_adding();
                tx.instant();
            })
            .child(
                // The button sits inside the page's own inset, so the menu takes the same one and
                // its edge lands on the button's.
                row()
                    .w(theme::FORM)
                    .pr(space::SM)
                    .justify_end()
                    .items_start()
                    .child(panel),
            ),
    );
}

/// The dialog a row's pencil opens: the name, the service's boxes, what a check answered, and the
/// three buttons. A new connector opens it too, so a row is never saved from memory.
pub fn dialog(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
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

    let cancel = button(
        k,
        "cancel-connector",
        Message::Cancel,
        Tone::Neutral,
        |s: &mut Screen, _| s.cancel_edit(),
    );
    let check = button(
        k,
        "check-connector",
        Message::Check,
        Tone::Neutral,
        |s: &mut Screen, _| s.check_edit(),
    );
    let save = button(
        k,
        "save-connector",
        Message::Save,
        Tone::Primary,
        |s: &mut Screen, _| s.save_edit(),
    );
    let footer = row()
        .key("dialog-foot")
        .w_full()
        .gap(space::SM)
        .items_center()
        .child(check)
        .child(el().grow(1.0))
        .child(cancel)
        .child(save);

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
                    words::text(Message::ConnectorRefused {
                        service: edit.service.clone(),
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
                text(words::text(Message::ConnectorChecked).into_owned())
                    .key("dialog-result")
                    .font(k.ty.small)
                    .color(k.c.success.fg),
            );
        }
        Some(Check::Refused { status, field }) => {
            if field.is_none() {
                body = body.child(
                    text(
                        words::text(Message::ConnectorRefused {
                            service: edit.service.clone(),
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
                text(words::text(Message::ConnectorUnreachable).into_owned())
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

    body = body.child(footer);

    Dialog::new("connector-dialog", title)
        .open(true)
        .fit()
        .width(theme::FORM_DIALOG)
        .body_padded(true)
        .on_close(|s: &mut Screen| s.cancel_edit())
        .child(body)
        .build(k, layer);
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

fn eye(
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
    button(
        k,
        "save",
        Message::Save,
        Tone::Primary,
        |s: &mut Screen, _| {
            s.save_agent();
        },
    )
}

/// A button that submits something takes the accent. One that steps aside sits on the card.
#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Primary,
    Neutral,
}

// The kit's own button, so a press has hover, a pressed fill, a focus ring and answers Return.
// The design draws it one row tall with 12 either side, which no kit size gives, so the box is set
// after the build and the states stay the kit's.
fn button(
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
