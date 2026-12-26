use rune::{El, KeyEvent, Transition, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextInput};

use crate::icons as marks;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};

pub(crate) const FIELD_KEY: &str = "find-query";
pub(crate) const REPLACE_KEY: &str = "find-replace";

/// The floating find bar over a document, pinned to its top-right corner.
pub(super) fn bar(s: &Screen, k: &Kit) -> El {
    let mut main = row()
        .key("find-main")
        .w_full()
        .h(theme::FIND_ROW)
        .pl(space::MD)
        .pr(space::SM)
        .gap(space::SM)
        .items_center();

    if s.find_replace_open {
        main = main.border_sides([0.0, 0.0, stroke::HAIRLINE, 0.0], k.c.border_base);
    }

    main = main.child(
        TextInput::new(&s.find_query)
            .plain()
            .label(words::text(Message::FindInDocument).into_owned())
            .placeholder(words::text(Message::FindInDocument).into_owned())
            .text_style(k.ty.ui)
            .height(theme::ROW_HEIGHT)
            .width(None)
            .on_edit(|s: &mut Screen| &mut s.find_query)
            .build(k)
            .key(FIELD_KEY)
            .grow(1.0)
            .shrink()
            .min_w(0.0),
    );

    if let Some((shown, no_match)) = count_label(s) {
        let ink = match no_match {
            true => k.c.text_faint,
            false => k.c.text_muted,
        };
        let style = k.ty.ui.features("'tnum' 1");

        main = main.child(
            row()
                .key("find-count")
                .role("status")
                .min_w(theme::FIND_COUNT)
                .justify_end()
                .child(text(shown).font(style).color(ink).max_lines(1)),
        );
    }

    let has = !s.find_matches.is_empty();

    main = main
        .child(icon_button(
            k,
            "find-prev",
            &marks::CHEVRON_UP,
            Message::FindPrevious,
            !has,
            false,
            |s: &mut Screen, tx: &mut Tx| {
                s.find_step(-1);
                s.focus_find = true;
                tx.instant();
            },
        ))
        .child(icon_button(
            k,
            "find-next",
            &marks::CHEVRON_DOWN,
            Message::FindNext,
            !has,
            false,
            |s: &mut Screen, tx: &mut Tx| {
                s.find_step(1);
                s.focus_find = true;
                tx.instant();
            },
        ))
        .child(icon_button(
            k,
            "find-replace-toggle",
            &marks::REPLACE,
            Message::Replace,
            false,
            s.find_replace_open,
            |s: &mut Screen, tx: &mut Tx| {
                s.toggle_find_replace();
                tx.instant();
            },
        ))
        .child(icon_button(
            k,
            "find-close",
            &marks::CLOSE,
            Message::CloseFind,
            false,
            false,
            |s: &mut Screen, tx: &mut Tx| {
                s.close_find();
                tx.instant();
            },
        ));

    let mut card = col()
        .key("find-bar")
        .role("search")
        .label(words::text(Message::FindInDocument).into_owned())
        .pin(None, Some(space::SM), Some(space::SM), None)
        .w(theme::FIND)
        .radius(k.radius.sm)
        .border(stroke::HAIRLINE, k.c.border_base)
        .fill(k.c.bg_base)
        .clip_rounded(k.radius.sm)
        .child(main);

    if s.find_replace_open {
        card = card.child(replace_row(s, k));
    }

    card.transition(Transition::none())
        .on_key_preview(|s: &mut Screen, event: &KeyEvent, tx: &mut Tx| s.find_keys(event, tx))
}

fn replace_row(s: &Screen, k: &Kit) -> El {
    let has = !s.find_matches.is_empty();

    row()
        .key("find-replace-row")
        .w_full()
        .items_center()
        .gap(space::SM)
        .pl(space::MD)
        .pr(space::SM)
        .pt(space::SM)
        .pb(space::SM)
        .child(
            TextInput::new(&s.find_replacement)
                .plain()
                .label(words::text(Message::ReplaceWith).into_owned())
                .placeholder(words::text(Message::ReplaceWith).into_owned())
                .text_style(k.ty.ui)
                .height(space::XXXL)
                .width(None)
                .on_edit(|s: &mut Screen| &mut s.find_replacement)
                .build(k)
                .key(REPLACE_KEY)
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .child(
            row()
                .key("find-replace-actions")
                .items_center()
                .gap(space::XS)
                .shrink()
                .child(replace_button(
                    k,
                    "find-replace-one",
                    Message::Replace,
                    !has,
                    |s: &mut Screen, tx: &mut Tx| {
                        s.replace_with_notice(false, tx);
                    },
                ))
                .child(replace_button(
                    k,
                    "find-replace-all",
                    Message::ReplaceAll,
                    !has,
                    |s: &mut Screen, tx: &mut Tx| {
                        s.replace_with_notice(true, tx);
                    },
                )),
        )
}

fn icon_button(
    k: &Kit,
    key: &str,
    glyph: &'static rune::Icon,
    label: Message,
    disabled: bool,
    pressed: bool,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    let shown = words::text(label).into_owned();

    IconButton::new(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .label(shown.clone())
        .help(shown)
        .disabled(disabled)
        .pressed(pressed)
        .on_press(press)
        .build(k)
        .key(key)
}

fn replace_button(
    k: &Kit,
    key: &str,
    label: Message,
    disabled: bool,
    press: impl Fn(&mut Screen, &mut Tx) + 'static,
) -> El {
    Button::new(words::text(label).into_owned())
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .disabled(disabled)
        .on_press(press)
        .build(k)
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .radius(k.radius.sm)
        .key(key)
}

fn count_label(s: &Screen) -> Option<(String, bool)> {
    if s.find_query.text.is_empty() {
        return None;
    }

    if s.find_matches.is_empty() {
        return Some((words::text(Message::NoMatches).into_owned(), true));
    }

    let at = s.find_at.min(s.find_matches.len() - 1) + 1;

    Some((
        words::text(Message::MatchCount {
            at,
            count: s.find_matches.len(),
        })
        .into_owned(),
        false,
    ))
}
