use rune::{El, col, icon, row};
use rune_kit::{Button, ControlSize, Kit, Toast};

use crate::icons as marks;
use crate::screen::{Screen, Where};
use crate::text::{self as words, Message};
use crate::theme::{self, space};

/// A failure as a toast over the window: a panel is narrow, and the sentence has to be read
/// whole wherever it happened.
pub fn notice(s: &Screen, k: &Kit) -> Option<El> {
    let notice = s.notice.as_ref()?;

    // The mark carries the danger colour, so a failure reads as one before the words do.
    let mark = row()
        .key("mark")
        .size(theme::font::MD, theme::font::MD)
        .child(icon(&marks::ALERT, theme::font::MD).color(k.c.danger.fg));

    // A sentence wraps rather than ending in an ellipsis: the line has to read whole wherever the
    // person was, which is why it is a toast and not a word inside a panel.
    let mut toast = Toast::new("notice", notice.text.clone())
        .wrap_title(true)
        .lead(mark)
        .closable()
        .on_close(|s: &mut Screen| s.notice = None)
        .role("alert");

    // The tree's own failure can be asked for again from the same toast. The word starts on the
    // title's own column, so the two never sit ragged.
    if notice.at == Where::Tree && notice.retry.is_some() {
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
    Some(
        col()
            .key("toast-layer")
            .role("region")
            .label(words::text(Message::Notifications).into_owned())
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .items_center()
            .justify_end()
            .pb(space::XXXXL)
            .child(toast.build(k)),
    )
}
