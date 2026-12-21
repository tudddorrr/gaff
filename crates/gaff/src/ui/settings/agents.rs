use rune::{El, Tx, col, icon, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use crate::icons as marks;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space};

use super::forms::{Tone, button, mark_button};
use super::top;

// The page: the Add agent button at its head, then one group per subscription that holds a row.
// A device with no agent says what one is, and grows the button from the middle of the page.
pub(super) fn agents(s: &Screen, k: &Kit) -> El {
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
pub(super) fn subscriptions(s: &Screen) -> Menu {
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
