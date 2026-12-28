use rune::{El, col, icon, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Toast};

use crate::icons as marks;
use crate::screen::{Screen, Where};
use crate::text::{self as words, Message};
use crate::theme::{self, space};

/// A failure as a toast over the window: a panel is narrow, and the sentence has to be read
/// whole wherever it happened.
pub fn notice(s: &Screen, k: &Kit) -> El {
    // The layer stays mounted so the toast child plays its own slide-out when it leaves.
    let layer = col()
        .key("toast-layer")
        .role("region")
        .label(words::text(Message::Notifications).into_owned())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .justify_end()
        .pb(space::XXXXL);
    let Some(notice) = s.notice.as_ref() else {
        return layer;
    };

    // A sentence wraps rather than ending in an ellipsis: the line has to read whole wherever the
    // person was, which is why it is a toast and not a word inside a panel.
    let mut toast = Toast::new("notice", notice.text.clone())
        .wrap_title(true)
        .closable()
        .on_close(|s: &mut Screen| s.notice = None)
        .role(match notice.undo {
            true => "status",
            false => "alert",
        });

    // The mark carries the danger colour, so a failure reads as one before the words do.
    if !notice.undo {
        toast = toast.lead(
            row()
                .key("mark")
                .size(theme::font::MD, theme::font::MD)
                .child(icon(&marks::ALERT, theme::font::MD).color(k.c.danger.fg)),
        );
    }

    if notice.undo {
        toast = toast.child(
            row().key("undo-row").w_full().child(
                Button::new(words::text(Message::Undo).into_owned())
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Regular)
                    .on_press(|s: &mut Screen, tx: &mut rune::Tx| {
                        s.notice = None;
                        s.undo_document(tx);
                    })
                    .build(k)
                    .key("undo"),
            ),
        );
    } else if notice.at == Where::Tree && notice.retry.is_some() {
        // The tree's own failure can be asked for again from the same toast. The word starts on the
        // title's own column, so the two never sit ragged.
        toast = toast.child(
            row()
                .key("retry-row")
                .w_full()
                .pl(space::XXL + space::XS)
                .child(
                    Button::new(words::text(Message::Retry).into_owned())
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut Screen, _: &mut rune::Tx| s.retry_notice())
                        .build(k)
                        .key("retry"),
                ),
        );
    }

    // Centred over the window's foot, clear of both panels. The toast is placed here rather than
    // through a toast region, because a region pins itself to an edge and this window has
    // something worth covering at every edge.
    layer.child(toast.build(k))
}
