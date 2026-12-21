use rune::{El, Tx, col, icon, row, text};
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
use connectors::connectors;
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

// The page's own bar: the one button that starts a row, at its trailing edge.
pub(super) fn top(button: El) -> El {
    row()
        .key("page-top")
        .w_full()
        .h(theme::space::XXXL)
        .px(space::SM)
        .justify_end()
        .child(row().child(button))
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
