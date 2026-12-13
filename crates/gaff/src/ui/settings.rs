use rune::{El, TextEdit, Tx, col, el, icon, row, text, text_input};
use rune_kit::shell::SidebarRow;
use rune_kit::{
    Button, ButtonVariant, Combobox, ComboboxOption, ControlSize, Dialog, Kit, Menu, MenuItem,
    TextArea,
};

use crate::http::agent::Check as Asked;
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
        Page::Agents => column.child(agents(s, k)),
        Page::Connectors => column.child(connectors(s, k)),
    }
}

// The page: the Add agent button at its head, then one group per subscription that holds a row.
// A device with no agent says what one is, and grows the button from the middle of the page.
fn agents(s: &Screen, k: &Kit) -> El {
    let mut groups = col().key("agent-groups").w_full().gap(space::XXXL);
    let page = col().key("agent-page").w_full().gap(space::XXL);

    if s.agents.is_empty() {
        return page.child(row().grow(1.0).child(agent_empty(s, k)));
    }

    for provider in s.providers() {
        let rows = s.agents_of(&provider.id);

        if rows.is_empty() {
            continue;
        }

        let mut group = col()
            .key(format!("group/{}", provider.name))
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
                        text(provider.name.clone())
                            .font(rune::TextStyle {
                                weight: 600.0,
                                ..k.ty.ui
                            })
                            .color(k.c.text_base),
                    ),
            );
        let mut listed = col().key("group-rows").w_full().gap(space::XS);

        for agent in rows {
            listed = listed.child(agent_row(s, k, agent));
        }

        group = group.child(listed);
        groups = groups.child(group);
    }

    page.child(top(subscriptions(s)
        .trigger(add_button(k))
        .build_trigger(k)))
        .child(groups)
}

// The button that opens the subscriptions. It stands at the page's head, and in the middle while
// the page holds nothing.
fn add_button(k: &Kit) -> El {
    button(k, "add-agent", Message::AddAgent, Tone::Primary, |s, _| {
        s.toggle_adding()
    })
}

// The subscriptions an agent can be added under, on the button that opened them, so the list
// hangs from that button wherever the page puts it.
fn subscriptions(s: &Screen) -> Menu {
    let mut menu = Menu::new("add-menu")
        .label(words::text(Message::AddAgent).into_owned())
        .open(s.adding)
        .placement(rune_kit::Placement::BottomEnd)
        .padding(space::SM)
        // The same width and gap the services menu keeps, so the two menus look alike.
        .min_width(theme::MENU)
        .gutter(space::XS)
        .on_close(|s: &mut Screen| s.stop_adding());

    for provider in s.providers() {
        let id = provider.id.clone();

        menu = menu.item(
            MenuItem::new(provider.name.clone())
                .key(format!("menu/{}", provider.name))
                .lead(icon(marks::provider(&provider.id), theme::font::SM))
                .on_select(move |s: &mut Screen| s.start_agent(&id)),
        );
    }

    menu
}

// One agent: the provider's mark in its tile, the name, the model and its effort, then the two
// marks that act on it.
fn agent_row(s: &Screen, k: &Kit, agent: &crate::http::Agent) -> El {
    let edit = agent.id.clone();
    let remove = agent.id.clone();

    row()
        .key(format!("agent/{}", agent.id))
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
                .key("agent-tile")
                .size(theme::ROW_HEIGHT - space::XS, theme::ROW_HEIGHT - space::XS)
                .center()
                .radius(k.radius.sm)
                .fill(k.c.bg_base)
                .child(
                    icon(marks::provider(&agent.provider), theme::font::SM).color(k.c.text_muted),
                ),
        )
        .child(
            row()
                .key("agent-label")
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(space::SM)
                .items_center()
                .child(
                    // The name holds one column, so every model stands on the same line.
                    text(agent.name.clone())
                        .min_w(theme::AGENT)
                        .max_w(theme::FORM / 2.0)
                        .truncate()
                        .font(k.ty.ui)
                        .color(k.c.text_base),
                )
                .child(
                    text(s.agent_meta(agent))
                        .grow(1.0)
                        .shrink()
                        .truncate()
                        .font(k.ty.small)
                        .color(k.c.text_faint),
                ),
        )
        .child(
            row()
                .key("agent-acts")
                .items_center()
                .gap(space::XS)
                .child(mark_button(
                    k,
                    "edit",
                    &marks::PENCIL,
                    Message::Edit,
                    move |s: &mut Screen, tx: &mut Tx| {
                        s.open_agent(&edit);
                        tx.instant();
                    },
                ))
                .child(mark_button(
                    k,
                    "remove",
                    &marks::TRASH,
                    Message::Remove,
                    move |s: &mut Screen, tx: &mut Tx| {
                        s.ask_remove_agent(remove.clone());
                        tx.instant();
                    },
                )),
        )
}

// A device with no agent yet: what one does, and the button that makes one. The button stands in
// the middle with the words, because the page's own head has nothing to hold.
fn agent_empty(s: &Screen, k: &Kit) -> El {
    col()
        .key("agent-empty")
        .w_full()
        .grow(1.0)
        .items_center()
        .justify_center()
        .gap(space::SM)
        .child(
            text(words::text(Message::NoAgentsYet).into_owned())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(
            text(words::text(Message::NoAgentText).into_owned())
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .wrap()
                .w_full()
                .max_w(theme::MENU * 2.0)
                .align(rune::Align::Center),
        )
        .child(
            row()
                .mt(space::MD)
                .child(subscriptions(s).trigger(add_button(k)).build_trigger(k)),
        )
}

// The page: the Add connector button at its head, then one group per service that holds a row.
fn connectors(s: &Screen, k: &Kit) -> El {
    let mut groups = col().key("connector-groups").w_full().gap(space::XXXL);
    let page = col()
        .key("connector-page")
        .w_full()
        .gap(space::XXL)
        .child(top(button(
            k,
            "add-connector",
            Message::AddConnector,
            Tone::Primary,
            |s: &mut Screen, _| s.start_adding(),
        )));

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
fn top(button: El) -> El {
    row()
        .key("page-top")
        .w_full()
        .h(theme::space::XXXL)
        .px(space::SM)
        .justify_end()
        .child(row().child(button))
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

/// The subscriptions an agent can be added under, or the services a connector can be added for,
/// under the button that opened them. A press outside closes the menu, and so does a choice.
pub fn menu(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
    if s.page == Page::Agents {
        if s.adding {
            subscriptions(s).build_overlay(k, layer);
        }

        return;
    }

    if !s.adding {
        return;
    }

    let mut panel = col()
        .key("add-menu")
        .w(theme::MENU)
        .padding(space::SM)
        .gap(space::XXS)
        .radius(k.radius.lg)
        .border(theme::stroke::HAIRLINE, k.c.border_base)
        .fill(k.c.bg_base);

    for service in s.services() {
        let source = service.id;
        let label = service.label.clone();

        panel = panel.child(menu_row(
            k,
            &label,
            marks::service(source.as_str()),
            move |s: &mut Screen, tx: &mut Tx| {
                s.add_connector(source);
                tx.instant();
            },
        ));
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

// One row of the add menu: a mark, then the name it adds under.
fn menu_row(
    k: &Kit,
    label: &str,
    mark: &'static rune::Icon,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    row()
        .key(format!("menu/{label}"))
        .w_full()
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .gap(space::SM)
        .items_center()
        .radius(k.radius.sm)
        .hover_fill(k.c.hover)
        .cursor(rune::Cursor::Pointer)
        .on_press(press)
        .child(icon(mark, theme::font::SM).color(k.c.text_muted))
        .child(text(label.to_string()).font(k.ty.ui).color(k.c.text_base))
}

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
fn model_picker(s: &Screen, k: &Kit, openings: &mut Vec<El>) -> El {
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
fn effort_picker(s: &Screen, k: &Kit, efforts: &[String], openings: &mut Vec<El>) -> El {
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
fn console_link(k: &Kit, href: &str) -> El {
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
