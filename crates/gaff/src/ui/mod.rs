use std::rc::Rc;

use freya::prelude::*;

use crate::theme::{self, font};
use crate::ui::chat::Chat;

pub(crate) mod button;
pub(crate) mod chat;
mod editor;
pub(crate) mod offline;
pub(crate) mod settings;
pub(crate) mod sidebar;
pub(crate) mod switch;

pub use crate::screen::{Screen, Status};
pub use crate::startup::{Start, start_from_env};
pub use crate::tree::{Child, Drop, Line, Release, Row};

pub fn write<T: 'static>(mut state: State<T>, value: T) {
    state.set(value);
}

pub fn take<T: 'static>(mut state: State<Option<T>>) -> Option<T> {
    state.take()
}

pub fn app(start: Start) -> impl IntoElement {
    use_provide_theme(theme::gaff_theme);

    let screen = use_hook(move || Rc::new(Screen::new(start)));

    use_future({
        let screen = Rc::clone(&screen);
        let inner = Rc::clone(&screen);

        move || {
            let screen = Rc::clone(&inner);

            async move { screen.load().await }
        }
    });

    use_future({
        let inner = Rc::clone(&screen);

        move || {
            let document = inner.open.read().clone();
            let screen = Rc::clone(&inner);

            async move { screen.connect(document).await }
        }
    });

    let status = screen.status.clone();
    // The document field holds the keyboard while a person types, so it names itself here.
    let editing = use_a11y();
    let mut children = vec![ContextMenuViewer::new().into_element()];

    if screen.base.is_some() {
        // A page holds the whole window, so the tree and the chat stand down behind it.
        if screen.settings.read().is_some() {
            children.push(settings::screen(&screen));
        } else {
            children.push(workspace(&screen, editing));

            if let Some(ghost) = screen.ghost() {
                children.push(ghost);
            }

            if let Some(dialog) = sidebar::dialog(&screen) {
                children.push(dialog);
            }
        }
    } else {
        children.push(offline::offline(&status));
    }

    let keys = {
        let screen = Rc::clone(&screen);
        let mut chord = sidebar::keys(&screen, editing);

        move |event: Event<KeyboardEventData>| {
            if event.key == Key::Named(NamedKey::Escape) {
                screen.cancel_delete();
                screen.close_settings();

                return;
            }

            chord(event);
        }
    };

    let follow = {
        let screen = Rc::clone(&screen);

        move |event: Event<PointerEventData>| {
            let at = event.data().global_location();

            screen.track((at.x, at.y));
        }
    };
    let let_go = release_anywhere(&screen);
    let let_go_wherever = {
        let screen = Rc::clone(&screen);

        move |_: Event<PointerEventData>| {
            screen.release(None);
        }
    };

    rect()
        .expanded()
        .theme_background()
        .theme_color()
        .font_size(font::XS)
        .on_global_key_down(keys)
        .on_global_pointer_move(follow)
        .on_global_pointer_up(let_go_wherever)
        .on_mouse_up(let_go)
        .children(children)
}

pub fn release_anywhere(screen: &Screen) -> impl FnMut(Event<MouseEventData>) + 'static + Clone {
    let screen = screen.clone();

    move |_| {
        screen.release(None);
    }
}

pub fn first_row(screen: &Screen) -> Option<Row> {
    screen.children(None).first().map(Child::row)
}

fn workspace(screen: &Screen, editing: AccessibilityId) -> Element {
    // A room holds the chat, so a window shows none until a document has a name.
    let room = screen
        .open
        .read()
        .clone()
        .filter(|document| screen.named(document))
        .map(|_| {
            ResizablePanel::new(PanelSize::px(theme::CHAT))
                .min_size(theme::CHAT_FLOOR)
                .child(Chat::new(screen))
        });

    // The tree and the chat take a drag from their starting width, and the pane keeps the rest.
    rect()
        .expanded()
        .child(
            ResizableContainer::new()
                .direction(Direction::Horizontal)
                .panel(
                    ResizablePanel::new(PanelSize::px(theme::SIDEBAR))
                        .min_size(theme::SIDEBAR_FLOOR)
                        .child(sidebar::sidebar(screen)),
                )
                .panel(
                    ResizablePanel::new(PanelSize::percent(100.))
                        .child(editor::pane(screen, editing)),
                )
                .panel(room),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    // A style call takes a token from `crate::theme`, never a number.
    const SIZED: &[&str] = &[
        ".font_size(",
        ".padding(",
        ".spacing(",
        ".margin(",
        ".corner_radius(",
        "Size::px(",
    ];

    // A copy call takes a message from `crate::text`, never a literal.
    const COPY: &[&str] = &[".text", ".placeholder", ".a11y_alt", ".child"];

    // Split, so this file does not name the string it forbids.
    const COLOR: &str = concat!("Color::", "from_");

    fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(dir).expect("src is readable") {
            let path = entry.expect("a dir entry").path();

            if path.is_dir() {
                sources(&path, out);

                continue;
            }

            // The two catalogues hold the only literals the app is allowed.
            if path
                .file_name()
                .is_some_and(|name| name == "theme.rs" || name == "text.rs")
            {
                continue;
            }

            let text = fs::read_to_string(&path).expect("a source file");

            out.push((path.display().to_string(), text));
        }
    }

    fn raw_value(line: &str, call: &str) -> bool {
        let Some(at) = line.find(call) else {
            return false;
        };

        line[at + call.len()..].starts_with(|letter: char| letter.is_ascii_digit())
    }

    fn quoted(line: &str, call: &str) -> bool {
        let Some(at) = line.find(call) else {
            return false;
        };

        line[at + call.len()..].starts_with("(\"")
    }

    #[test]
    fn ui_names_no_raw_value() {
        let mut files = Vec::new();

        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );

        assert!(files.len() > 5, "the walk found the sources");

        for (name, text) in files {
            for line in text
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
            {
                for call in SIZED {
                    assert!(
                        !raw_value(line, call),
                        "{name}: a raw value stands where a token belongs: {line}"
                    );
                }

                for call in COPY {
                    assert!(
                        !quoted(line, call),
                        "{name}: a literal stands where a message belongs: {line}"
                    );
                }

                assert!(
                    !line.contains(COLOR),
                    "{name}: a raw colour stands outside the theme: {line}"
                );
            }
        }
    }
}
