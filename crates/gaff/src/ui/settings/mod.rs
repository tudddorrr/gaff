use rune::{El, Tx, col, row, text};
use rune_kit::Kit;
use rune_kit::shell::SidebarRow;

use crate::icons as marks;
use crate::screen::{Page, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space};
use crate::ui::topbar;

mod agents;
mod connectors;
mod dialogs;
mod forms;

use agents::{agents, subscriptions};
use connectors::{connectors, services};
pub use dialogs::dialog;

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

/// One group the page lists: the name over the rows it holds.
pub(super) fn group(k: &Kit, name: &str, rows: Vec<El>) -> El {
    let mut listed = col().key("group-rows").w_full().gap(space::XS);

    for child in rows {
        listed = listed.child(child);
    }

    col()
        .key(format!("group/{name}"))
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
                    text(name.to_string())
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base),
                ),
        )
        .child(listed)
}

/// A page with no row yet: what one does, and the button that makes one when the page has none at
/// its head.
pub(super) fn empty(k: &Kit, key: &str, title: Message, body: Message, action: Option<El>) -> El {
    let empty = col()
        .key(key)
        .w_full()
        .grow(1.0)
        .items_center()
        .justify_center()
        .gap(space::SM)
        .child(
            text(words::text(title).into_owned())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(
            text(words::text(body).into_owned())
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .wrap()
                .w_full()
                .max_w(theme::MENU * 2.0)
                .align(rune::Align::Center),
        );

    match action {
        Some(action) => empty.child(action),
        None => empty,
    }
}

// The page's own bar: the one button that starts a row, at its trailing edge.
pub(super) fn top(button: El) -> El {
    row()
        .key("page-top")
        .w_full()
        .h(theme::space::XXXL)
        .px(space::SM)
        .justify_end()
        .child(button)
}

/// The subscriptions an agent can be added under, or the services a connector can be added for,
/// under the button that opened them. A press outside closes the menu, and so does a choice.
pub fn menu(s: &Screen, k: &Kit, layer: &mut Vec<El>) {
    if !s.adding {
        return;
    }

    match s.page {
        Page::Agents => subscriptions(s).build_overlay(k, layer),
        Page::Connectors => services(s).build_overlay(k, layer),
    }
}
