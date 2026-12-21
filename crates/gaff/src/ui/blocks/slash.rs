use rune::{Cx, El, col, row, text};
use rune_kit::Kit;

use crate::screen::Screen;
use crate::text::{self as words, Message};
use crate::theme::{self, space, stroke};
use crate::ui::markdown::{self, Block};

use super::selection::block_row;
use super::{hits, label};

// The list a typed slash opens, under the line the caret stands on.
pub(super) fn slash_menu(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    s.slash.as_ref()?;

    let query = s.slash_query();
    let slash = s.slash.as_ref()?;
    let at = cx.caret(&Screen::block_key(&slash.block))?;
    let (across, down) = cx.window_size();
    let found = hits(query);
    let rows = found.len().max(1) as f32;
    let height = rows * (theme::ROW_HEIGHT + theme::ROW_GAP) + space::SM * 2.0;
    let width = theme::MENU;
    let x = at[0].clamp(space::SM, (across - width - space::SM).max(space::SM));
    let y = match at[1] + at[3] + space::SM + height > down {
        true => (at[1] - height - space::SM).max(theme::TOPBAR),
        false => at[1] + at[3] + space::SM,
    };
    let listed = match found.is_empty() {
        true => row()
            .key("slash-none")
            .h(theme::ROW_HEIGHT)
            .px(space::SM)
            .items_center()
            .child(
                text(words::text(Message::NoBlock).into_owned())
                    .font(k.ty.ui)
                    .color(k.c.text_faint),
            ),
        false => {
            let current = s.slash.as_ref().map_or(0, |slash| slash.pick);

            col()
                .key("slash-rows")
                .w_full()
                .gap(theme::ROW_GAP)
                .children(found.into_iter().enumerate().map(|(index, block)| {
                    block_row(k, block, index == current, move |s: &mut Screen| {
                        s.slash_take(block)
                    })
                }))
        }
    };

    Some(
        col()
            .key("slash-menu")
            .absolute(x, y)
            .w(width)
            .h(height)
            .radius(k.radius.md)
            .border(stroke::HAIRLINE, k.c.border_base)
            .fill(k.c.bg_base)
            .padding(space::SM)
            // A press in the menu leaves the keyboard in the document, so the slash and its query
            // stand while the row is pressed.
            .preserve_focus_on_press(true)
            .child(listed),
    )
}

// The block a line holds while it has no words yet, drawn in the faint ink at the block's own size.
pub(super) fn placeholder(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> Option<El> {
    let focused = s.focused()?;

    if focused.edit.anchor != focused.edit.focus || !focused.edit.focused {
        return None;
    }

    let block = s.empty_block()?;
    let at = cx.caret(&s.focused_key()?)?;
    // The name draws at the size the block's words will take, so the line it names is the line
    // that is coming.
    // The name draws in the line height the field gives that size, so its box is the caret's box.
    let size = match block {
        Block::Heading(level) => markdown::heading_size(level),
        _ => crate::theme::font::SM,
    };
    let style = rune::TextStyle {
        size,
        weight: match block {
            Block::Heading(_) => 600.0,
            _ => k.ty.ui.weight,
        },
        line_height: size * crate::theme::LINE,
        ..k.ty.ui
    };

    Some(
        text(words::text(label(block)).into_owned())
            .absolute(at[0], at[1])
            .font(style)
            .color(k.c.text_faint)
            .max_lines(1),
    )
}
