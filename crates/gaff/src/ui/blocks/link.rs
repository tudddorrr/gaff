use rune::{Cx, El, Key, KeyEvent, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextInput};

use crate::icons as marks;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};

use super::place_menu;
use crate::ui::document_row;

pub(crate) const URL_KEY: &str = "link-url";
pub(crate) const TEXT_KEY: &str = "link-text";

pub(crate) fn holds_key(path: Option<&str>, key: &str) -> bool {
    path.is_some_and(|path| path.contains(key) || (key == URL_KEY && path.contains(TEXT_KEY)))
}

// The link box the Link mark opens for the words the selection covers.
pub(super) fn link_prompt(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    let linking = s.linking.as_ref()?;
    let hits = s.link_hits();
    let searching = s.link_searches_documents();
    let (across, down) = cx.window_size();
    let width = theme::DIALOG;
    let field = space::XL + space::SM + theme::ROW_HEIGHT;
    let actions = space::XXL;
    let listed = match hits.is_empty() {
        true => theme::ROW_HEIGHT,
        false => hits.len() as f32 * theme::ROW_HEIGHT + (hits.len() as f32 - 1.0) * space::XXS,
    };
    let height = space::LG * 2.0
        + field
        + match linking.words.is_some() {
            true => space::MD + field,
            false => 0.0,
        }
        + space::MD
        + actions
        + match searching {
            true => space::MD + listed,
            false => 0.0,
        };
    let (x, y) = match linking.anchor {
        Some((x, top, bottom)) => place_menu(
            x,
            bottom + space::XS,
            top - height - space::XS,
            width,
            height,
            across,
            down,
        ),
        None => place_menu(
            (across - width) / 2.0,
            theme::TOPBAR + space::XXXL,
            theme::TOPBAR + space::XXXL - height - space::XS,
            width,
            height,
            across,
            down,
        ),
    };
    let input = TextInput::new(&linking.url)
        .label(words::text(Message::Link).into_owned())
        .placeholder(words::text(Message::LinkPrompt).into_owned())
        .width(None)
        .height(theme::ROW_HEIGHT)
        .on_edit(|s: &mut Screen| &mut s.linking.as_mut().expect("the link prompt is open").url)
        .on_key_preview(|s: &mut Screen, event: &KeyEvent, tx: &mut rune::Tx| keys(s, event, tx))
        .build(k)
        .key(URL_KEY)
        .no_focus_ring();
    let field_box = labelled(k, "link-field", Message::Link, input);
    let words_box = linking.words.as_ref().map(|kept| {
        let input = TextInput::new(&kept.text)
            .label(words::text(Message::LinkText).into_owned())
            .placeholder(kept.hint.clone().unwrap_or_default())
            .width(None)
            .height(theme::ROW_HEIGHT)
            .on_edit(|s: &mut Screen| {
                &mut s
                    .linking
                    .as_mut()
                    .and_then(|linking| linking.words.as_mut())
                    .expect("the link prompt is open")
                    .text
            })
            .on_key_preview(|s: &mut Screen, event: &KeyEvent, tx: &mut rune::Tx| {
                keys(s, event, tx)
            })
            .build(k)
            .key(TEXT_KEY)
            .no_focus_ring();

        labelled(k, "link-words", Message::LinkText, input)
    });
    let cancel = Button::new(words::text(Message::Cancel).into_owned())
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut Screen| s.cancel_link())
        .build(k)
        .key("link-cancel");
    let apply = Button::new(words::text(Message::Apply).into_owned())
        .on_press(|s: &mut Screen| s.apply_link_choice())
        .build(k)
        .key("link-apply");

    let mut card = col()
        .key("link-menu")
        .absolute(x, y)
        .w(width)
        .radius(k.radius.md)
        .border(stroke::HAIRLINE, k.c.border_base)
        .fill(k.c.bg_base)
        .padding(space::LG)
        .gap(space::MD)
        .transition(rune::Transition::none())
        .child(field_box);

    if let Some(words_box) = words_box {
        card = card.child(words_box);
    }

    if searching {
        match hits.is_empty() {
            true => {
                card = card.child(
                    row()
                        .key("link-no-hits")
                        .w_full()
                        .h(theme::ROW_HEIGHT)
                        .px(space::SM)
                        .items_center()
                        .child(
                            text(words::text(Message::NoMatchingDocuments).into_owned())
                                .font(k.ty.ui)
                                .color(k.c.text_muted),
                        ),
                );
            }
            false => {
                let chosen = linking.pick.min(hits.len().saturating_sub(1));

                card = card.child(col().key("link-hits").w_full().gap(space::XXS).children(
                    hits.iter().enumerate().map(|(at, hit)| {
                        let document = hit.id.clone();

                        document_row::row(
                            k,
                            format!("link-hit/{}", hit.id.as_str()),
                            hit,
                            at == chosen,
                            theme::DIALOG * 0.6,
                            move |s: &mut Screen, tx: &mut rune::Tx| {
                                s.pick_link_document(&document);
                                tx.instant();
                            },
                        )
                    }),
                ));
            }
        }
    }

    Some(
        card.child(
            row()
                .key("link-actions")
                .w_full()
                .gap(space::SM)
                .justify_end()
                .children([cancel, apply]),
        ),
    )
}

// One label over one field of the prompt.
fn labelled(k: &Kit, key: &str, label: Message, input: El) -> El {
    col()
        .key(key)
        .w_full()
        .gap(space::SM)
        .child(
            text(words::text(label).into_owned())
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(input)
}

fn keys(s: &mut Screen, event: &KeyEvent, tx: &mut rune::Tx) -> bool {
    match event.key {
        Key::Escape => {
            s.cancel_link();
            tx.instant();

            true
        }
        Key::Down => {
            s.link_step(1);
            tx.instant();

            true
        }
        Key::Up => {
            s.link_step(-1);
            tx.instant();

            true
        }
        Key::Enter => {
            s.apply_link_choice();
            tx.instant();

            true
        }
        _ => false,
    }
}

fn link_action(
    k: &Kit,
    key: &str,
    glyph: &'static rune::Icon,
    name: Message,
    press: impl Fn(&mut Screen, &mut rune::Tx) + 'static,
) -> El {
    let named = words::text(name).into_owned();

    IconButton::new(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .label(named.clone())
        .help(named)
        .on_press(press)
        .build(k)
        .key(key)
}

// The small card a hovered link opens under its words: its address or document title, a copy
// button, and icons to edit or delete the link.
pub(super) fn link_hover_pop(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    if s.linking.is_some() {
        return None;
    }

    let hover = s.link_hover.as_ref()?;
    let (label, missing) = match crate::document_link::target(&hover.url) {
        Some(id) => match s.documents.iter().find(|document| document.id == id) {
            Some(document) => (document.title.clone(), false),
            None => (words::text(Message::MissingDocument).into_owned(), true),
        },
        None => (hover.url.clone(), false),
    };
    let (across, down) = cx.window_size();
    let max = theme::DIALOG;
    let height = space::XXXL;
    let (x, y) = place_menu(
        hover.rect[0],
        hover.rect[1] + hover.rect[3] + space::XS,
        hover.rect[1] - height - space::XS,
        max,
        height,
        across,
        down,
    );
    let copy = link_action(
        k,
        "link-copy",
        &marks::COPY,
        Message::CopyLink,
        |s: &mut Screen, tx: &mut rune::Tx| {
            if let Some(link) = &s.link_hover {
                tx.copy(link.url.clone());
            }
        },
    );
    let edit = link_action(
        k,
        "link-edit",
        &marks::PENCIL,
        Message::Edit,
        |s: &mut Screen, tx: &mut rune::Tx| {
            if s.edit_hovered_link() {
                tx.instant();
            }
        },
    );
    let delete = link_action(
        k,
        "link-delete",
        &marks::TRASH,
        Message::Delete,
        |s: &mut Screen, tx: &mut rune::Tx| {
            if s.delete_hovered_link() {
                tx.instant();
            }
        },
    );

    Some(
        row()
            .key("link-hover")
            .absolute(x, y)
            .h(height)
            .max_w(max)
            .pl(space::MD)
            .pr(space::XS)
            .gap(space::SM)
            .items_center()
            .radius(k.radius.md)
            .border(stroke::HAIRLINE, k.c.border_base)
            .fill(k.c.layer_01)
            .keeps_text_selection()
            .on_hover_change(|s: &mut Screen, inside: bool, _: &mut rune::Tx| {
                s.set_link_pop_hover(inside);
            })
            .child(
                col().key("link-hover-text").min_w(0.0).shrink().child(
                    text(label)
                        .font(k.ty.ui)
                        .color(match missing {
                            true => k.c.text_muted,
                            false => k.c.text_base,
                        })
                        .truncate()
                        .max_lines(1),
                ),
            )
            .child(
                row()
                    .key("link-hover-actions")
                    .gap(space::XXS)
                    .items_center()
                    .children([copy, edit, delete]),
            ),
    )
}
