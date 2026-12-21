use rune::{Cx, El, Key, KeyEvent, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit, TextInput};

use crate::icons as marks;
use crate::screen::{Mark, Screen};
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};

use super::MARK_COLUMNS;

// The address box the Link mark opens for the words the selection covers.
pub(super) fn link_prompt(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    let linking = s.linking.as_ref()?;
    let (across, down) = cx.window_size();
    let width = theme::DIALOG;
    let height = space::LG * 2.0 + theme::ROW_HEIGHT + space::MD + space::XXL;
    let anchor = linking.anchor.unwrap_or((
        (across - width) / 2.0 + width / 2.0,
        theme::TOPBAR + space::XXXL,
    ));
    // The popover's left edge lines up with the Link button's own left edge, padding and all,
    // so it reads as growing out of the button that opened it. Editing a hovered link takes the
    // place its link card had instead.
    let lined_up = match linking.from_hover {
        Some(rect) if rect[0] + width + space::SM > across => {
            (across - width - space::SM).max(space::SM)
        }
        Some(rect) => rect[0],
        None => match match (s.menu_ready, s.menu_closed) {
            (true, false) => s.menu_spot(),
            _ => None,
        } {
            Some((menu_x, _)) => {
                let content = theme::MENU - 2.0 * space::MD;
                let cell =
                    (content - (MARK_COLUMNS as f32 - 1.0) * space::SM) / MARK_COLUMNS as f32;
                let column = Mark::ALL
                    .iter()
                    .position(|mark| *mark == Mark::Link)
                    .unwrap_or(0)
                    % MARK_COLUMNS;

                menu_x
                    + space::MD
                    + column as f32 * (cell + space::SM)
                    + (cell - theme::ROW_HEIGHT) / 2.0
            }
            None => anchor.0 - width / 2.0,
        },
    };
    let x = lined_up.clamp(space::SM, (across - width - space::SM).max(space::SM));
    let below = match linking.from_hover {
        Some(rect) => rect[1] + rect[3] + space::XS,
        None => anchor.1 + theme::ROW_HEIGHT / 2.0 + space::XS,
    };
    let y = match below + height + space::SM > down {
        true => match linking.from_hover {
            Some(rect) => (rect[1] - height - space::XS).max(theme::TOPBAR + space::SM),
            None => (anchor.1 - theme::ROW_HEIGHT / 2.0 - space::XS - height)
                .max(theme::TOPBAR + space::SM),
        },
        false => below,
    };
    let input = TextInput::new(&linking.url)
        .label(words::text(Message::Link).into_owned())
        .placeholder(words::text(Message::LinkPrompt).into_owned())
        .width(None)
        .height(theme::ROW_HEIGHT)
        .on_edit(|s: &mut Screen| &mut s.linking.as_mut().expect("the link prompt is open").url)
        .on_submit(|s: &mut Screen, tx: &mut rune::Tx| {
            s.apply_link();
            tx.instant();
        })
        .on_key(|s: &mut Screen, event: &KeyEvent, _: &mut rune::Tx| {
            if event.key == Key::Escape {
                s.cancel_link();

                return true;
            }

            false
        })
        .build(k)
        .key("link-url")
        .no_focus_ring();
    let cancel = Button::new(words::text(Message::Cancel).into_owned())
        .variant(ButtonVariant::Ghost)
        .on_press(|s: &mut Screen| s.cancel_link())
        .build(k)
        .key("link-cancel");
    let apply = Button::new(words::text(Message::Apply).into_owned())
        .on_press(|s: &mut Screen| s.apply_link())
        .build(k)
        .key("link-apply");

    Some(
        col()
            .key("link-menu")
            .absolute(x, y)
            .w(width)
            .radius(k.radius.md)
            .border(stroke::HAIRLINE, k.c.border_base)
            .fill(k.c.bg_base)
            .padding(space::LG)
            .gap(space::MD)
            .transition(rune::Transition::none())
            .child(input)
            .child(
                row()
                    .key("link-actions")
                    .w_full()
                    .gap(space::SM)
                    .justify_end()
                    .children([cancel, apply]),
            ),
    )
}

// One icon button on the link card: a transparent square that lights under the pointer.
fn link_action(
    k: &Kit,
    key: &str,
    glyph: &'static rune::Icon,
    name: Message,
    press: impl Fn(&mut Screen, &mut rune::Tx) + 'static,
) -> El {
    let named = words::text(name.clone()).into_owned();

    row()
        .key(key)
        .role("button")
        .label(named.clone())
        .help(named)
        .size(theme::ROW_HEIGHT, theme::ROW_HEIGHT)
        .center()
        .radius(k.radius.md)
        .focusable(false)
        .cursor(rune::Cursor::Pointer)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(k.c.hover)
        .press_fill(k.c.pressed)
        .on_press(press)
        .child(icon(glyph, theme::font::MD).color(k.c.icon_muted))
}

// The small card a hovered link opens under its words: its address, a copy button, and icons to
// edit or delete the link.
pub(super) fn link_hover_pop(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    if s.linking.is_some() {
        return None;
    }

    let hover = s.link_hover.as_ref()?;
    let (across, down) = cx.window_size();
    let max = theme::DIALOG;
    let height = space::XXXL;
    let x = match hover.rect[0] + max + space::SM > across {
        true => (across - max - space::SM).max(space::SM),
        false => hover.rect[0],
    };
    let below = hover.rect[1] + hover.rect[3] + space::XS;
    let y = match below + height + space::SM > down {
        true => (hover.rect[1] - height - space::XS).max(theme::TOPBAR + space::SM),
        false => below,
    };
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
            let anchor = tx.press_point().map(|p| (p.window_x, p.window_y));

            if s.edit_hovered_link(anchor) {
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
                    text(hover.url.clone())
                        .font(k.ty.ui)
                        .color(k.c.text_base)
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
