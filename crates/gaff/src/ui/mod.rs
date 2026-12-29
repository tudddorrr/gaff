use rune::{Cx, Drag, El, Key, KeyEvent, Tx, col, el, row};
use rune_kit::Kit;

use crate::drag::{DWELL, Dwell};
use crate::keys::{self, Action};
use crate::screen::{Mark, Screen};
use crate::theme::{self, GRIP, space};
use crate::tree::{Drop, Row};

pub(crate) mod blocks;
pub(crate) mod chat;
mod divider;
mod document_row;
mod editor;
pub(crate) mod editor_copy;
mod editor_lists;
mod editor_read;
mod editor_table;
pub(crate) mod find;
pub(crate) mod markdown;
pub(crate) mod offline;
mod quote;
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
    // Rune draws an element's `help` tooltip in the kit's own tooltip look.
    cx.help_look(
        rune_kit::TooltipStyle::from_kit(&k, rune_kit::TooltipAppearance::Compact).help_look(),
    );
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

    layer.push(toast::notice(s, &k));

    // The menus and the placeholder stand over the document at the caret or the selection.
    layer.extend(blocks::overlays(s, &k, cx));

    // The window names its root, so a flow can capture exactly what a person sees.
    editor::root_paste(rune_kit::root(body.fill(k.c.page), layer).key("window"))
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

    let chat_shown = room.is_some();
    let window_w = cx.window_size().0;
    let middle = (window_w
        - s.sidebar
        - theme::GRIP * 2.0
        - match chat_shown {
            true => s.chat_width + space::SM,
            false => 0.0,
        })
    .max(0.0);
    let bar_min = (middle * 0.5)
        .max(theme::BAR_MIN)
        .min((middle - space::XXXL * 2.0).max(0.0));
    let mut panels = row()
        .key("work")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(sidebar::sidebar(s, k))
        .child(grip(s, Edge::Sidebar))
        .child(editor::pane(s, &theme::doc_kit(), cx, bar_min));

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
    let floor = theme::PANEL_FLOOR;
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
        if d.phase == rune::Phase::Down {
            s.grip_from = Some(start);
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

        if s.linking.is_some() {
            s.cancel_link();
            tx.instant();

            return true;
        }

        if s.code_title_block.is_some() {
            s.cancel_code_title();
            tx.instant();

            return true;
        }

        if s.code_language.is_some() {
            s.close_code_language();
            tx.instant();

            return true;
        }

        if s.find_open {
            s.close_find();
            tx.instant();

            return true;
        }

        // Escape in the title of a document that was just made takes the document back.
        if in_title(tx) && s.fresh.is_some() {
            s.cancel_title();
            tx.instant();

            return true;
        }

        if s.settings {
            s.close_settings();
            tx.instant();

            return true;
        }
    }

    // Cmd+F toggles the find bar over the open document when nothing else holds the keyboard.
    if event.is_command('f') && s.can_toggle_find(in_title(tx)) {
        s.toggle_find();
        tx.instant();

        return true;
    }

    // A name field and the confirm own the keys they need. The document's title is a name field
    // for the document, so a chord waits while a person types in it.
    if s.renaming.is_some() || s.confirm.is_some() || in_title(tx) {
        return false;
    }

    // A person closes or reopens a tab with this chord while the workspace shows. On a settings
    // page nothing runs.
    if let Some(action) = keys::tab_action(event) {
        if !s.settings {
            match action {
                keys::TabAction::Close => {
                    if let Some(document) = s.open.clone() {
                        s.close_tab(&document);
                    }
                }
                keys::TabAction::Reopen => s.reopen_last_closed(),
            }

            tx.instant();
        }

        return true;
    }

    // A block change across the whole document answers the undo chords when no field holds the
    // keyboard. A focused block answers them through its own preview handler.
    if s.open.is_some() && !s.searching && s.linking.is_none() {
        if keys::undo(event) {
            if s.undo_document(tx) {
                tx.instant();
            }

            return true;
        }

        if keys::redo(event) {
            if s.redo_document(tx) {
                tx.instant();
            }

            return true;
        }
    }

    // The chord beside the search mark opens the palette, wherever the keyboard was.
    if event.is_command('k') {
        search::start(s, tx);

        return true;
    }

    // With no field holding the keyboard, the document's own chord takes every block, so a
    // person can copy the whole page. A field that has the keyboard answers its own select all.
    if event.is_command('a') && s.open.is_some() && tx.focused().is_none() {
        tx.select_all_text("blocks");

        return true;
    }

    // A selection across blocks has no focused field behind it, so the window removes or replaces
    // it here.
    if s.open.is_some() && !s.searching && s.linking.is_none() && !s.chosen.is_empty() {
        let plain = !event.mods.cmd && !event.mods.ctrl && !event.mods.alt;

        if plain
            && event.key == Key::Tab
            && let Some(changed) = s.shift_selected_lists(match event.mods.shift {
                true => -1,
                false => 1,
            })
        {
            if changed {
                keep_shifted_selection(s, tx);
                tx.instant();
            }

            return true;
        }

        if plain && matches!(event.key, Key::Backspace | Key::Delete) {
            if s.replace_selection("", tx) {
                tx.instant();
            }

            return true;
        }

        if let Key::Text(typed) = &event.key
            && !event.is_command_chord()
            && s.replace_selection(typed, tx)
        {
            tx.instant();

            return true;
        }

        if event.is_command('c') && tx.text_selection().is_none() {
            let copied = s.restored_copy().to_string();

            if !copied.is_empty() {
                tx.copy(copied);
            }

            return true;
        }

        if event.is_command('x') {
            let copied = tx
                .text_selection()
                .and_then(|selection| editor_copy::selection_markdown_for(&s.blocks, selection))
                .or_else(|| {
                    let text = s.restored_copy();

                    (!text.is_empty()).then(|| text.to_string())
                });

            if let Some(copied) = copied
                && !copied.is_empty()
            {
                tx.copy(copied);
            }

            if s.replace_selection("", tx) {
                tx.instant();
            }

            return true;
        }
    }

    // The formatting chords put their mark on the selection, as the menu's buttons do.
    if s.open.is_some()
        && !s.searching
        && s.linking.is_none()
        && let Some(mark) = Mark::ALL
            .into_iter()
            .find(|mark| mark.chord().is_some_and(|chord| chord.matches(event)))
    {
        s.toggle_mark(mark);
        tx.instant();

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

fn keep_shifted_selection(s: &mut Screen, tx: &mut Tx) {
    s.selection_hold = false;

    if s.restore_chosen_selection(tx) {
        return;
    }

    let kit = theme::kit(true);
    let mut list_paths = Vec::new();

    editor_lists::list_paths(&s.blocks, |id, path| {
        list_paths.push((id.to_string(), path))
    });

    let mut marks = Vec::new();

    for piece in &s.chosen {
        let Some(block) = s.blocks.iter().find(|block| block.id == piece.block) else {
            continue;
        };
        let key = format!("read-{}", piece.block);
        let old = s
            .selection_marks
            .iter()
            .find(|mark| mark.path().split('/').any(|segment| segment == key));
        let path = match block.kind.is_list() {
            true => {
                let Some((_, relative)) = list_paths.iter().find(|(id, _)| id == &piece.block)
                else {
                    continue;
                };
                let Some(head) = old.and_then(|mark| mark.path().split("/blocks/").next()) else {
                    continue;
                };

                format!("{head}/blocks/{relative}")
            }
            false => match old {
                Some(mark) => mark.path().to_string(),
                None => continue,
            },
        };
        let read = markdown::block_read(block.kind, &block.edit.text, &kit);
        let range = read.shown_range(piece.from..piece.to);
        let Some(text) = read.shown.get(range.clone()) else {
            continue;
        };

        marks.push(rune::TextMark::new(path, range, text.to_string()));
    }

    if marks.is_empty() {
        return;
    }

    s.restored_marks = marks;
    s.restored_text = editor_copy::chosen_markdown(&s.blocks, &s.chosen);
    s.selection_hold = true;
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

// The block a focus path names, when it names a block's field: the path runs
// `…/blocks/wrap-<id>/block-<id>/…` or `…/table-field-<id>/…`.
fn block_in(path: &str) -> Option<String> {
    for marker in ["/table-field-", "/block-"] {
        let Some(at) = path.find(marker) else {
            continue;
        };
        let rest = &path[at + marker.len()..];
        let end = rest.find('/')?;

        return Some(rest[..end].to_string());
    }

    None
}

// Whether the document's title holds the keyboard. Its inner editor carries a key of its own, so
// the path is what names the field.
fn in_title(tx: &Tx) -> bool {
    tx.focused_path()
        .is_some_and(|path| path.contains("doc-title"))
}

/// Everything a background task cannot reach the window to do: the newest tree answer, and a
/// closed folder a carried row has rested on long enough to open.
pub fn poll(s: &mut Screen, seconds: f64, tx: &mut Tx) -> bool {
    let mut changed = s.received();

    if let Some(row) = s.scroll_row.clone()
        && s.name_of(&row).is_some()
    {
        s.reveal(&row);
        s.scroll_row = None;
        tx.scroll_into_view(format!("row/{}", row.key()));
        changed = true;
    }

    changed |= s.tick_status(seconds);

    if let Some(wait) = s.status_wake(seconds) {
        tx.wake_after(wait);
    }

    if let Some(wait) = s.mark_wake(seconds) {
        tx.wake_after(wait);
    }

    if let Some(wait) = s.bar_wake() {
        tx.wake_after(wait);
    }

    if let Some(wait) = s.status_roll_wake() {
        tx.wake_after(wait);
    }

    if let Some(wait) = s.thinking_wake(seconds) {
        tx.wake_after(wait);
    }

    if s.open_unfocused {
        s.open_unfocused = false;

        if !s.focus_title {
            tx.blur();
        }
    }

    // The field a person just asked for takes the keyboard: the bar's search while it shows, the
    // document's own when a document opens. The ask repeats until the field takes it, because the
    // pointer that asked is still releasing in the frame the field comes in.
    // A document just made is named in its title, which takes the keyboard once the row that
    // holds its name is on screen.
    if s.focus_title {
        let named = s
            .open
            .clone()
            .and_then(|id| s.name_of(&Row::Document(id)))
            .is_some_and(|name| name == s.title.text);

        if in_title(tx) {
            s.focus_title = false;
            s.pending_focus = None;
        } else if named {
            tx.focus("doc-title", false);
        }
    }

    if s.focus_find {
        let held = tx
            .focused_path()
            .is_some_and(|path| path.split('/').any(|part| part == find::FIELD_KEY));

        if held {
            s.focus_find = false;
        } else {
            tx.focus(find::FIELD_KEY, false);
        }
    }

    if s.focus_find_replace {
        let held = tx
            .focused_path()
            .is_some_and(|path| path.split('/').any(|part| part == find::REPLACE_KEY));

        if held {
            s.focus_find_replace = false;
        } else {
            tx.focus(find::REPLACE_KEY, false);
        }
    }

    // A block a split, a join, an arrow or a press asked for takes the keyboard even from the block
    // it came from. The ask repeats until the field that carries the key holds it, so a block the
    // view has not drawn yet still gets the keyboard on the frame it shows.
    let pending = s.pending_focus.as_ref().map(|id| s.focus_key(id));
    let wanted = match s.searching {
        true => Some(search::FIELD_KEY.to_string()),
        false if s.code_title_block.is_some() && pending.is_none() => s
            .code_title_block
            .as_ref()
            .map(|block| blocks::title::key(block)),
        false if s.code_language.is_some() => Some(blocks::code_language::FIELD_KEY.to_string()),
        false if s.linking.is_some() => Some(blocks::link::URL_KEY.to_string()),
        false if pending.is_some() && !s.focus_title && s.renaming.is_none() => pending.clone(),
        false => None,
    };

    if let Some(key) = wanted {
        // The palette owns the keyboard while it shows, even if the mark that opened it holds
        // focus. The document's fields only take it when nothing else has, so they never steal.
        // A block field's inner editor carries its own key, so the path is what names it.
        // The link prompt's two fields share the keyboard, so a Tab to the words is not taken back.
        let held = tx.focused_path().is_some_and(|path| {
            path.contains(key.as_str())
                || (key == blocks::link::URL_KEY && path.contains(blocks::link::TEXT_KEY))
        });
        let free = key == search::FIELD_KEY
            || key == blocks::code_language::FIELD_KEY
            || key == blocks::link::URL_KEY
            || s.code_title_block.is_some()
            || tx.focused().is_none()
            || s.pending_focus.is_some();

        if held {
            if let Some(id) = crate::screen::Screen::block_of_key(&key) {
                let id = id.to_string();

                s.pending_focus = None;
                s.focused_block = Some(id.clone());
                s.only_block_focus(&id);
            }
        } else if free {
            tx.focus(key, false);
        }
    }

    // A title saves when the keyboard leaves it, as a row's name does.
    if !in_title(tx) {
        s.commit_title();
    }

    // The block the keyboard stands in is the block drawn as a field; every other block draws as
    // text, so a drag selects across them. A keyboard that left the blocks, for the title or for
    // nothing at all, takes the field with it, and the block lets go of its focus flag so the text
    // stays read-only while the keyboard is away.
    if s.pending_focus.is_none() {
        match tx.focused_path().and_then(block_in) {
            Some(id) => {
                if s.focused_block.as_deref() != Some(id.as_str()) {
                    s.only_block_focus(&id);
                    tx.instant();
                }

                if s.find_open && !s.focus_find && !s.focus_find_replace {
                    s.forget_find_back();
                }

                s.focused_block = Some(id);
            }
            None if s.focused_block.take().is_some() => {
                for block in &mut s.blocks {
                    block.edit.focused = false;
                }

                tx.instant();
            }
            None => {}
        }
    }

    // The caret steps out of a mark it cannot see before a keystroke can land in front of one.
    s.settle_caret();
    let table = s.table_edit.as_ref().map(|edit| edit.block.clone());

    if let Some(id) = table {
        s.edit_table_cell(&id);
    }

    let had_focus = s.focused_block.is_some();

    changed |= s.settle_blocks();

    if !had_focus && s.focused_block.is_some() {
        s.pending_focus = None;
    }
    s.sync_history();
    changed |= s.settle_find();

    if s.find_open && s.take_find_scroll() {
        s.scroll_find(tx);
        changed = true;
    }

    changed |= s.settle_menus(seconds, tx);
    changed |= s.settle_block_list(seconds, tx);
    changed |= s.settle_link_popover(seconds, tx);

    // What the person typed goes to the room, and what the room holds comes back.
    changed |= s.pushed();
    // Where the caret stands goes to the other windows on the same room.
    s.announce();

    if let Some(replica) = s.replica.clone() {
        changed |= s.take_room(&replica);
    }

    if let Some(key) = s.pending_scroll.take() {
        tx.scroll_key_to(key, space::XXXL);
        tx.instant();
        changed = true;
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
        scenes: crate::scenes::SCENES,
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
mod guardrails;
