use rune::{El, Tx, col, icon, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use crate::http::connector;
use crate::icons as marks;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space};

use super::forms::{Tone, button, mark_button};
use super::{empty, group, top};

// The page: the Add connector button at its head, then one group per service that holds a row.
pub(super) fn connectors(s: &Screen, k: &Kit) -> El {
    let mut groups = col().key("connector-groups").w_full().gap(space::XXXL);
    let page = col()
        .key("connector-page")
        .w_full()
        .gap(space::XXL)
        .child(top(services(s).trigger(add_button(k)).build_trigger(k)));

    if s.connectors.is_empty() {
        return page.child(row().grow(1.0).child(empty(
            k,
            "connector-empty",
            Message::NoConnectorsYet,
            Message::ConnectorsEmpty,
            None,
        )));
    }

    for service in s.services() {
        let rows = s.connectors_of(&service.id);

        if rows.is_empty() {
            continue;
        }

        let listed = rows
            .into_iter()
            .map(|connector| connector_row(k, connector))
            .collect();

        groups = groups.child(group(k, &service.label, listed));
    }

    page.child(groups)
}

/// The button that opens the services.
fn add_button(k: &Kit) -> El {
    button(
        k,
        "add-connector",
        Message::AddConnector,
        Tone::Primary,
        |s, _| s.start_adding(),
    )
}

/// The services a connector can be added for, on the button that opened them.
pub(super) fn services(s: &Screen) -> Menu {
    let mut menu = Menu::new("add")
        .label(words::text(Message::AddConnector).into_owned())
        .open(s.adding)
        .placement(rune_kit::Placement::BottomEnd)
        .padding(space::SM)
        .min_width(theme::MENU)
        .gutter(space::XS)
        .on_close(|s: &mut Screen| s.stop_adding());

    for service in s.services() {
        let source = service.id;

        menu = menu.item(
            MenuItem::new(service.label.clone())
                .key(format!("menu/{}", service.label))
                .lead(icon(marks::service(source.as_str()), theme::font::SM))
                .on_select(move |s: &mut Screen| s.add_connector(source)),
        );
    }

    menu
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
