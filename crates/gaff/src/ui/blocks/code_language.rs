use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, icon, row, text, text_input};
use rune_kit::shell::SidebarRow;
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};

use crate::code_language;
use crate::icons as marks;
use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};

pub(crate) const FIELD_KEY: &str = "code-language-search";

/// The button a code block carries at its top-right: the block's code language name and a chevron.
pub(crate) fn button(
    s: &Screen,
    k: &Kit,
    block: &crate::screen::LiveBlock,
    id: &str,
    locked: bool,
) -> El {
    let name = code_language::label(block.code_language.as_deref());
    let shown = name.clone();
    let open = s
        .code_language
        .as_ref()
        .is_some_and(|pick| pick.block == id);
    let press_id = id.to_string();
    let style = super::code_style(k);

    Button::new(words::text(Message::CodeLanguage).into_owned())
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .label_with(move |_, ink| text(shown.clone()).font(style).color(ink))
        .trailing_with(|color| {
            icon(&rune_kit::glyphs::CHEVRON_DOWN, crate::theme::font::SM).color(color)
        })
        .expanded(open)
        .disabled(locked)
        .on_press(move |s: &mut Screen, tx: &mut Tx| {
            if s.code_language
                .as_ref()
                .is_some_and(|pick| pick.block == press_id)
            {
                s.close_code_language();
            } else {
                s.open_code_language(&press_id);
            }

            tx.instant();
        })
        .build(k)
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .radius(k.radius.sm)
        .key(format!("lang-{id}"))
}

/// The copy button beside a code block's code language: presses put the block's words on the clipboard.
pub(crate) fn copy_button(k: &Kit, id: &str) -> El {
    let label = words::text(Message::CopyCode).into_owned();
    let key = format!("copy-{id}");
    let id = id.to_string();

    IconButton::new(&marks::COPY)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .label(label.clone())
        .help(label)
        .on_press(move |s: &mut Screen, tx: &mut Tx| {
            if let Some(block) = s.blocks.iter().find(|block| block.id == id) {
                tx.copy(block.edit.text.clone());
            }
        })
        .build(k)
        .size(theme::ROW_HEIGHT, theme::ROW_HEIGHT)
        .radius(k.radius.sm)
        .key(key)
}

/// The searchable code language list a code block opens, under its code language button.
pub(super) fn menu(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    let pick = s.code_language.as_ref()?;
    let rect = cx.window_layout(&format!("lang-{}", pick.block))?;
    let (across, down) = cx.window_size();
    let hits = s.code_language_hits();
    let width = theme::CODE_LANGUAGE_MENU;
    let visible = hits.len().clamp(1, 8) as f32;
    let height = space::SM * 2.0
        + theme::ROW_HEIGHT
        + space::SM
        + theme::CODE_LANGUAGE_LIST
            .min(visible * theme::ROW_HEIGHT + (visible - 1.0) * theme::ROW_GAP);
    let x =
        (rect[0] + rect[2] - width).clamp(space::SM, (across - width - space::SM).max(space::SM));
    let y = match rect[1] + rect[3] + space::XS + height > down {
        true => (rect[1] - height - space::XS).max(theme::TOPBAR),
        false => rect[1] + rect[3] + space::XS,
    };
    let chosen = code_language::entry_for(
        s.blocks
            .iter()
            .find(|block| block.id == pick.block)
            .and_then(|block| block.code_language.as_deref()),
    );
    let current = pick.pick.min(hits.len().saturating_sub(1));
    let field = row()
        .key("code-language-field")
        .w_full()
        .h(theme::ROW_HEIGHT)
        .px(space::SM)
        .gap(space::XS)
        .items_center()
        .radius(k.radius.sm)
        .border(stroke::HAIRLINE, k.c.text_accent)
        .fill(k.c.page)
        .child(icon(&marks::SEARCH, crate::theme::font::SM).color(k.c.text_muted))
        .child(
            text_input(&pick.query, k.ty.ui)
                .key(FIELD_KEY)
                .label(words::text(Message::SearchCodeLanguages).into_owned())
                .grow(1.0)
                .shrink()
                .color(k.c.text_base)
                .caret(k.c.text_accent, k.selection())
                .placeholder(
                    words::text(Message::SearchCodeLanguages).into_owned(),
                    k.c.text_faint,
                )
                .on_edit(|s: &mut Screen| {
                    &mut s
                        .code_language
                        .as_mut()
                        .expect("the code language picker is open")
                        .query
                }),
        );
    let listed = match hits.is_empty() {
        true => row()
            .key("code-language-none")
            .h(theme::ROW_HEIGHT)
            .px(space::SM)
            .items_center()
            .child(
                text(words::text(Message::NoCodeLanguage).into_owned())
                    .font(k.ty.ui)
                    .color(k.c.text_faint),
            ),
        false => col()
            .key("code-language-rows")
            .w_full()
            .max_h(theme::CODE_LANGUAGE_LIST)
            .scroll(ScrollSpec::default())
            .gap(theme::ROW_GAP)
            .children(hits.into_iter().enumerate().map(|(index, entry)| {
                let token = entry.token;
                let block = pick.block.clone();
                let mut built = SidebarRow::new(entry.name.to_string())
                    .height(theme::ROW_HEIGHT)
                    .select_only()
                    .selected(index == current)
                    .on_select(move |s: &mut Screen, _: &mut Tx| {
                        s.choose_code_language(&block, token);
                    });
                if chosen.is_some_and(|entry| entry.token == token) {
                    built = built.trailing(
                        icon(&rune_kit::glyphs::CHECK, crate::theme::font::SM).color(k.c.text_base),
                    );
                }

                built.build(k).key(format!(
                    "code-language-{}",
                    if entry.token.is_empty() {
                        "plain"
                    } else {
                        entry.token
                    }
                ))
            })),
    };

    Some(
        col()
            .key("code-language-menu")
            .absolute(x, y)
            .w(width)
            .radius(k.radius.md)
            .border(stroke::HAIRLINE, k.c.border_base)
            .fill(k.c.bg_base)
            .padding(space::SM)
            .gap(space::SM)
            .child(field)
            .child(listed)
            .on_key_preview(|s: &mut Screen, event: &KeyEvent, tx: &mut Tx| keys(s, event, tx)),
    )
}

fn keys(s: &mut Screen, event: &KeyEvent, tx: &mut Tx) -> bool {
    match event.key {
        Key::Escape => {
            s.close_code_language();
            tx.instant();

            true
        }
        Key::Down => {
            s.code_language_step(1, tx);
            tx.instant();

            true
        }
        Key::Up => {
            s.code_language_step(-1, tx);
            tx.instant();

            true
        }
        Key::Enter => {
            s.code_language_pick();
            tx.instant();

            true
        }
        _ => false,
    }
}
