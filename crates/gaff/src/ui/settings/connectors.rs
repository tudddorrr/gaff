use rune::{El, Tx, col, icon, row, text};
use rune_kit::Kit;

use crate::http::connector;
use crate::icons as marks;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space};

use super::forms::{Tone, button, mark_button};
use super::top;

// The page: the Add connector button at its head, then one group per service that holds a row.
pub(super) fn connectors(s: &Screen, k: &Kit) -> El {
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
