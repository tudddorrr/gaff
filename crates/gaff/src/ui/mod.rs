use rune::{Cx, Drag, El, Key, KeyEvent, Tx, col, el, row};
use rune_kit::Kit;

use crate::drag::{DWELL, Dwell};
use crate::keys::{self, Action};
use crate::screen::Screen;
use crate::theme::{self, GRIP};
use crate::tree::Drop;

pub(crate) mod chat;
mod editor;
mod markdown;
pub(crate) mod offline;
mod search;
mod settings;
pub(crate) mod sidebar;
mod toast;
mod topbar;

pub use crate::startup::{Start, start_from_env};

/// The whole window: three panels when a server answers, one line when none does.
pub fn view(s: &Screen, cx: &mut Cx<Screen>) -> El {
    // A person writes here for an hour at a time, and the window keeps its own dark ground
    // whatever the system says.
    let k = theme::kit(true);
    let mut layer = Vec::new();

    let body = if s.base.is_some() {
        // A page holds the whole window, so the tree and the chat stand down behind it.
        if s.settings {
            settings::screen(s, &k, cx.chrome_insets())
        } else {
            workspace(s, &k, cx)
        }
    } else {
        offline::screen(&s.status, &k)
    };

    if s.settings {
        settings::menu(s, &k, &mut layer);
        settings::dialog(s, &k, &mut layer);
    }

    if let Some(confirm) = &s.confirm {
        sidebar::confirm(confirm, &k, &mut layer);
    }

    if let Some(palette) = search::palette(s, &k) {
        layer.push(palette);
    }

    if let Some(notice) = toast::notice(s, &k) {
        layer.push(notice);
    }

    // The window names its root, so a flow can capture exactly what a person sees.
    rune_kit::root(body.fill(k.c.page), layer).key("window")
}

fn workspace(s: &Screen, k: &Kit, cx: &mut Cx<Screen>) -> El {
    let insets = cx.chrome_insets();
    // A room holds the chat, so a window shows none until a document has a name, and none while
    // a person has put it away.
    let room = s
        .open
        .clone()
        .filter(|document| s.named(document))
        .filter(|_| s.chat_open)
        .map(|_| chat::chat(s, k));

    let mut panels = row()
        .key("work")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(sidebar::sidebar(s, k))
        .child(grip(s, Edge::Sidebar))
        .child(editor::pane(s, k));

    if let Some(room) = room {
        panels = panels.child(grip(s, Edge::Chat)).child(room);
    }

    col()
        .key("workspace")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .child(topbar::topbar(s, k, insets))
        .child(panels)
}

#[derive(Clone, Copy)]
enum Edge {
    Sidebar,
    Chat,
}

/// The edge a drag finds and the eye does not: a strip that sets how much room a panel holds.
fn grip(s: &Screen, edge: Edge) -> El {
    let start = match edge {
        Edge::Sidebar => s.sidebar,
        Edge::Chat => s.chat_width,
    };
    let floor = match edge {
        // One floor for both panels, so neither drags narrower than the other.
        Edge::Sidebar | Edge::Chat => theme::PANEL_FLOOR,
    };
    // The trailing panel grows leftwards, so its drag reads the other way.
    let way = match edge {
        Edge::Sidebar => 1.,
        Edge::Chat => -1.,
    };
    el().key(match edge {
        Edge::Sidebar => "sidebar-grip",
        Edge::Chat => "chat-grip",
    })
    .w(GRIP)
    .h_full()
    .cursor(rune::Cursor::ResizeEw)
    .on_drag(move |s: &mut Screen, d: &mut Drag, _: &mut Tx| {
        // The press names where the drag began, so a commit halfway does not move it again.
        match d.phase {
            rune::Phase::Down => s.grip_from = Some(start),
            rune::Phase::Move => {}
            rune::Phase::Up => {}
        }

        let Some(from) = s.grip_from else {
            return;
        };
        let next = (from + d.dx * way).clamp(floor, theme::PANEL_MAX);

        match edge {
            Edge::Sidebar => s.sidebar = next,
            Edge::Chat => s.chat_width = next,
        }

        if d.phase == rune::Phase::Up {
            s.grip_from = None;
        }
    })
}

/// The chords, the Escape key, and the row a chord acts on.
pub fn on_key(s: &mut Screen, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Escape {
        // A dialog over the page takes the key first, so one press closes one thing.
        if s.form.is_some() {
            s.close_form();
            tx.instant();

            return true;
        }

        if s.adding {
            s.stop_adding();
            tx.instant();

            return true;
        }

        if s.edit.is_some() {
            s.cancel_edit();
            tx.instant();

            return true;
        }

        if s.confirm.is_some() {
            s.cancel_confirm();

            return true;
        }

        if s.renaming.is_some() {
            s.cancel_rename();

            return true;
        }

        if s.settings {
            s.close_settings();
            tx.instant();

            return true;
        }
    }

    // A name field and the confirm own the keys they need.
    if s.renaming.is_some() || s.confirm.is_some() {
        return false;
    }

    // The chord beside the search mark opens the palette, wherever the keyboard was.
    if event.is_command('k') {
        search::start(s, tx);

        return true;
    }

    // The gear's chord opens the page it names, from wherever the keyboard was.
    if keys::settings_chord().matches(event) {
        s.open_settings();
        tx.instant();

        return true;
    }

    let Some(action) = keys::taken(event) else {
        return false;
    };

    run(s, action);
    tx.instant();

    true
}

fn run(s: &mut Screen, action: Action) {
    let selected = s.selected.clone();

    match action {
        Action::NewFolder => {
            let parent = s.create_parent();
            s.new_folder(parent);
        }
        Action::NewDocument => {
            let parent = s.create_parent();
            s.new_document(parent);
        }
        Action::Rename => {
            if let Some(row) = selected {
                s.start_rename(&row);
            }
        }
        Action::Delete => {
            if let Some(row) = selected {
                sidebar::ask_delete(s, &row);
            }
        }
    }
}

/// Everything a background task cannot reach the window to do: the newest tree answer, and a
/// closed folder a carried row has rested on long enough to open.
pub fn poll(s: &mut Screen, seconds: f64, tx: &mut Tx) -> bool {
    let mut changed = s.received();

    // The field a person just asked for takes the keyboard: the bar's search while it shows, the
    // document's own when a document opens. The ask repeats until the field takes it, because the
    // pointer that asked is still releasing in the frame the field comes in.
    let wanted = match s.searching {
        true => Some("search"),
        false if s.open.is_some() && s.focused_on != s.open && s.renaming.is_none() => {
            Some("editor")
        }
        false => None,
    };

    if let Some(key) = wanted {
        // The palette owns the keyboard while it shows, even if the mark that opened it holds
        // focus. The document's field only takes it when nothing else has, so it never steals.
        let free = key == "palette-search" || tx.focused().is_none();

        if tx.focused() == Some(key) {
            if key == "editor" {
                s.focused_on = s.open.clone();
            }
        } else if free {
            tx.focus(key, false);
        }
    }

    // What the person typed goes to the room, and what the room holds comes back.
    changed |= s.pushed();

    if let Some(replica) = s.replica.clone() {
        changed |= s.take_room(&replica);
    }

    if let Some(dwell) = s.dwell.clone() {
        let aimed = matches!(
            s.drag.as_ref().and_then(|drag| drag.drop.clone()),
            Some(Drop::Inside(folder)) if folder == dwell.folder
        );

        match (aimed, dwell.opens) {
            (false, _) => s.dwell = None,
            (true, None) => {
                s.dwell = Some(Dwell {
                    opens: Some(seconds + DWELL.as_secs_f64()),
                    ..dwell
                });
                tx.wake_after(DWELL);
            }
            (true, Some(opens)) if seconds >= opens => {
                s.expand(&dwell.folder);
                s.dwell = None;
                changed = true;
            }
            (true, Some(_)) => {}
        }
    }

    changed
}

/// The app the binary runs and the flow tests drive, so both take one path through startup.
pub fn app(start: Start) -> rune::App<Screen> {
    // One set for the whole window, the kit's own glyphs included.
    rune::text::set_icon_swap(Some(crate::icons::from_kit));

    let spec = rune::AppSpec::<Screen> {
        min_size: Some((720., 480.)),
        poll: Some(poll),
        on_key: Some(on_key),
        ..rune::AppSpec::new(
            crate::text::BRAND,
            (1280., 720.),
            || unreachable!("the app builds its own state"),
            view,
        )
    };
    // The band the platform centres the traffic lights in is the bar the app draws, so the two
    // sit on one line. A shorter band puts the lights above the words.
    let base = rune::App::new(spec).titlebar(rune::Titlebar::new(theme::TOPBAR));
    let handle = base.handle();
    // The state holds the window's handle, so work that lands later can still reach the screen.
    let ready = handle.clone();

    base.init(move || {
        let waker: rune::Waker = std::sync::Arc::new(move || ready.wake());
        let mut screen = Screen::new(start, handle, waker);
        screen.first_run();

        screen
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    // A style call takes a token from `crate::theme`, never a number. Zero names no size at all,
    // so it stands on its own.
    const SIZED: &[&str] = &[
        ".padding(",
        ".px(",
        ".py(",
        ".pt(",
        ".pb(",
        ".pl(",
        ".pr(",
        ".gap(",
        ".w(",
        ".h(",
        ".size(",
        ".radius(",
        ".max_w(",
        ".min_w(",
        ".max_h(",
        ".min_h(",
    ];

    // A copy call takes a message from `crate::text`, never a literal.
    const COPY: &[&str] = &[".text(", ".placeholder(", ".label(", ".description("];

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
        let rest = &line[at + call.len()..];

        rest.starts_with(|letter: char| letter.is_ascii_digit()) && !rest.starts_with('0')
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
