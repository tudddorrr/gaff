use rune::{Color, El, PointerPress, PopupItem, PopupMenu, Tx, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit};

use crate::icons as marks;
use crate::keys;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};
use crate::tree::Row;

/// The window's bar: the search and the chat at the leading edge, then the open documents, and
/// the gear at the trailing one. The platform's own controls sit over this band, so the bar
/// starts past them.
pub fn topbar(s: &Screen, k: &Kit, insets: rune::ChromeInsets) -> El {
    row()
        .key("topbar")
        .w_full()
        .h(theme::TOPBAR)
        .pl(insets.leading + space::LG)
        .pr(space::MD)
        .gap(space::SM)
        .items_center()
        .window_drag()
        .border_sides([0.0, 0.0, stroke::HAIRLINE, 0.0], k.c.border_base)
        .child(
            row()
                .key("bar-icons")
                .items_center()
                .gap(space::SM)
                .child(mark(
                    k,
                    &marks::SEARCH,
                    Message::SearchDocuments,
                    None,
                    // The search keeps the fill while its palette shows, as the chat does.
                    s.searching,
                    |s: &mut Screen, tx: &mut Tx| match s.searching {
                        true => {
                            crate::ui::search::close(s);
                            tx.instant();
                        }
                        false => crate::ui::search::start(s, tx),
                    },
                ))
                .child(mark(
                    k,
                    &marks::CHAT,
                    Message::Chat,
                    None,
                    // A mark that holds something open takes the fill a tab takes, so the bar
                    // says what is showing.
                    s.chat_open,
                    |s: &mut Screen, tx: &mut Tx| {
                        s.chat_open = !s.chat_open;
                        tx.instant();
                    },
                )),
        )
        .child(tabs(s, k))
        // The gear ends the bar: it opens another page rather than a surface on this one, so it
        // stands apart from the marks at the leading edge.
        .child(mark(
            k,
            &marks::SETTINGS,
            Message::Settings,
            Some(keys::settings_chord().label()),
            false,
            |s: &mut Screen, tx: &mut Tx| {
                s.open_settings();
                tx.instant();
            },
        ))
}

// A tab for every document a person has open, in the order they were opened.
fn tabs(s: &Screen, k: &Kit) -> El {
    let mut row = row()
        .key("tabs")
        .items_center()
        .gap(space::XS)
        .grow(1.0)
        .shrink()
        .min_w(0.0);

    for document in &s.tabs {
        // A tab names a document the server holds; one it does not is not drawn at all.
        if s.name_of(&Row::Document(document.clone())).is_some() {
            row = row.child(tab(s, k, document));
        }
    }

    row
}

// A mark in the bar: an icon button that names what it does, and the chord it answers when it has
// one.
fn mark(
    k: &Kit,
    glyph: &'static rune::Icon,
    name: Message,
    chord: Option<String>,
    held: bool,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    let label = words::labelled(&name, chord);
    let button = IconButton::new(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .label(label)
        .pressed(held)
        .on_press(press)
        .build(k)
        .key(format!("bar/{name:?}"));

    button
        .fill(match held {
            true => k.c.bg_base,
            false => Color::TRANSPARENT,
        })
        .hover_fill(k.c.bg_base)
        .hover(Color::TRANSPARENT)
}

// An open document: its name, and the mark that closes it while it is the one in force.
fn tab(s: &Screen, k: &Kit, document: &crate::ids::DocumentId) -> El {
    let name = s
        .name_of(&Row::Document(document.clone()))
        .unwrap_or_default();
    let active = s.open.as_ref() == Some(document);
    let ink = match active {
        true => k.c.text_base,
        false => k.c.text_muted,
    };

    let mut element = row()
        .key(format!("tab/{}", document.as_str()))
        .h(theme::ROW_HEIGHT)
        .px(space::MD)
        .gap(space::SM)
        .items_center()
        .radius(k.radius.sm)
        .fill(match active {
            true => k.c.bg_base,
            false => Color::TRANSPARENT,
        })
        .on_press({
            let document = document.clone();

            move |s: &mut Screen| s.open_document(document.clone())
        })
        .on_secondary_press({
            let document = document.clone();

            move |s: &mut Screen, at: PointerPress, tx: &mut Tx| {
                let menu = tab_menu(s);
                let pressed = document.clone();

                tx.popup_menu(
                    menu,
                    at,
                    move |s: &mut Screen, picked: Option<&str>, tx: &mut Tx| {
                        pick_tab(s, &pressed, picked, tx);
                    },
                );
            }
        })
        .child(
            text(name.clone())
                .font(k.ty.ui)
                .color(ink)
                .max_lines(1)
                .max_w(theme::TAB)
                .truncate(),
        );

    if active {
        let named = words::text(Message::CloseTab { name: name.clone() }).into_owned();
        let label = words::labelled(
            &Message::CloseTab { name },
            Some(keys::TabAction::Close.printed()),
        );
        let mut close = row()
            .key("close-tab")
            .role("button")
            .label(label)
            .help(named)
            .size(theme::font::XS, theme::font::XS)
            .center()
            .cursor(rune::Cursor::Pointer)
            .on_press({
                let document = document.clone();

                move |s: &mut Screen| s.close_tab(&document)
            })
            .child(icon(&marks::CLOSE, theme::font::XS).color(k.c.text_faint));
        let caps = keys::keycaps(keys::TabAction::Close.chord());

        if !caps.is_empty() {
            close = close.help_keys(caps);
        }

        element = element.child(close);
    }

    element
}

fn tab_menu(s: &Screen) -> PopupMenu {
    let mut close = PopupItem::new("close-tab", words::text(Message::CloseTabMenu).into_owned());

    if let Ok(shortcut) = keys::TabAction::Close.spec().parse() {
        close = close.key_equivalent(shortcut);
    }

    let mut menu = PopupMenu::new().item(close);

    if s.tabs.len() > 1 {
        menu = menu.item(PopupItem::new(
            "close-other-tabs",
            words::text(Message::CloseOtherTabs).into_owned(),
        ));
    }

    menu
}

fn pick_tab(s: &mut Screen, document: &crate::ids::DocumentId, picked: Option<&str>, tx: &mut Tx) {
    match picked {
        Some("close-tab") => s.close_tab(document),
        Some("close-other-tabs") => s.close_other_tabs(document),
        _ => {}
    }

    tx.instant();
}

// A bar that is nothing but the way back, above a page that holds the window. Its own contents
// stand where the workspace's first tab does, so the two bars agree.
pub fn back_bar(k: &Kit, insets: rune::ChromeInsets, title: Message) -> El {
    row()
        .key("topbar")
        .w_full()
        .h(theme::TOPBAR)
        .pl(insets.leading + space::XL)
        .pr(space::SM)
        .items_center()
        .window_drag()
        .border_sides([0.0, 0.0, stroke::HAIRLINE, 0.0], k.c.border_base)
        .child(
            IconButton::new(&marks::BACK)
                .variant(IconButtonVariant::GhostMuted)
                .control_size(ControlSize::Large)
                .label(words::text(Message::Back).into_owned())
                .on_press(|s: &mut Screen, tx: &mut Tx| {
                    s.close_settings();
                    tx.instant();
                })
                .build(k)
                .key("back"),
        )
        .child(
            text(words::text(title).into_owned())
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .ml(space::SM),
        )
}
