use rune::{Chord, ChordKey, ChordMod, Key, KeyEvent, KeyPlatform, Mods};

use gaff::text::{Message, text as words};

use super::Window;
use super::window::reads_as;
use super::{keyboard_on, when};

/// Presses the chord an action names, such as the rename chord a row's menu shows.
pub fn press_chord(test: &mut Window, action: gaff::keys::Action) {
    press_keys(test, action.chord());
}

/// Sends a chord and its modifiers to the window, then draws the frame the press changed.
pub fn press_keys(test: &mut Window, chord: Chord) {
    let mut mods = Mods::default();

    for modifier in chord.mods_on(KeyPlatform::current()) {
        match modifier {
            ChordMod::Primary => mods.cmd = true,
            ChordMod::Ctrl => mods.ctrl = true,
            ChordMod::Alt => mods.alt = true,
            ChordMod::Shift => mods.shift = true,
            ChordMod::Super => mods.logo = true,
            _ => {}
        }
    }

    let key = match chord.key() {
        ChordKey::Char(ch) => Key::Command(ch),
        ChordKey::Function(n) => Key::Function(n),
        ChordKey::Backspace => Key::Backspace,
        ChordKey::Delete => Key::Delete,
        ChordKey::Enter => Key::Enter,
        other => panic!("the chord names a key this test does not know: {other:?}"),
    };

    test.inner.key(KeyEvent { key, mods });
    test.inner.frame(0.);
    test.capture(false);
}

/// The links the window asked the system to open, in order, which headless runs record instead
/// of opening.
pub fn opened_links(test: &mut Window) -> Vec<String> {
    test.inner.take_url_requests()
}

/// Presses the control whose accessible name reads this, such as a header icon.
pub fn press_label(test: &mut Window, text: &str) {
    let at = point_by_label(test, text).unwrap_or_else(|| panic!("no control labelled {text}"));

    test.click_cursor(at);
}

/// Opens the search palette, types the query, and picks the listed document with Enter.
pub fn pick_document(test: &mut Window, query: &str, title: &str) {
    press_label(test, words(Message::SearchDocuments).as_ref());
    keyboard_on(test, "palette-search", "the palette's field");
    test.write_text(query);

    when(test, "the palette to list the match", |test| {
        point_by_label(test, title).map(|_| ())
    });

    test.press_key(Key::Enter);
}

/// Clicks the middle of the element that reads this text.
pub fn click(test: &mut Window, text: &str) {
    let point = super::point(test, text).unwrap_or_else(|| panic!("no label reads {text}"));

    test.click_cursor(point);
}

/// Presses the end of the first block's read text, which puts the caret at the end of its words.
pub fn press_first_block(test: &mut Window) {
    test.sync_and_update();

    let id = test
        .inner
        .state
        .blocks
        .first()
        .map(|block| block.id.clone())
        .expect("a first block");
    let key = format!("read-{id}");
    let rect = test
        .inner
        .elements()
        .into_iter()
        .find(|info| !info.exiting && info.key.as_deref() == Some(key.as_str()))
        .map(|info| info.rect)
        .unwrap_or_else(|| panic!("no read text for the first block"));

    test.click_cursor((
        (rect[0] + rect[2] - 4.0) as f64,
        (rect[1] + rect[3] - 4.0) as f64,
    ));
    settle(test);
}

/// Opens a row's menu with a right click at the middle of its words.
pub fn right_click(test: &mut Window, text: &str) {
    let point = super::point(test, text).unwrap_or_else(|| panic!("no label reads {text}"));

    test.right_click_cursor(point);
}

/// A wheel notch over a point, then the frames its glide needs.
pub fn wheel(test: &mut Window, at: (f64, f64), dy: f32) {
    test.inner.wheel(at.0 as f32, at.1 as f32, dy);
    test.poll_n(super::STEP, 15);
}

/// A few frames, so a field that just appeared has taken the keyboard.
pub fn settle(test: &mut Window) {
    test.poll_n(super::STEP, 5);
}

/// Clicks a field, which is the box a person types in and not the label over it.
pub fn click_field(test: &mut Window, name: &str) {
    test.sync_and_update();

    let at = test
        .inner
        .elements()
        .into_iter()
        .find(|info| info.role == "textbox" && info.accessible_name.as_deref() == Some(name))
        .map(|info| {
            let r = info.rect;

            ((r[0] + r[2] / 2.) as f64, (r[1] + r[3] / 2.) as f64)
        })
        .unwrap_or_else(|| panic!("no field reads {name}"));

    test.click_cursor(at);
}

/// The middle of the control whose accessible name reads this, for controls that carry an icon only.
pub fn point_by_label(test: &mut Window, text: &str) -> Option<(f64, f64)> {
    test.sync_and_update();

    let found: Vec<(rune::ElementInfo, (f64, f64))> = super::window::all_shown(test)
        .into_iter()
        .filter(|(info, _, _)| {
            let name = info
                .accessible_name
                .clone()
                .filter(|name| !name.is_empty())
                .or_else(|| info.label.clone());

            name.is_some_and(|name| reads_as(&name, text))
        })
        .map(|(info, _, center)| (info, center))
        .collect();

    // A word and the control that carries it read the same, so the control answers the press.
    found
        .iter()
        .find(|(info, _)| !info.role.is_empty())
        .or_else(|| found.first())
        .map(|(_, center)| *center)
}

/// Presses on one row and lets go over another, the way a person reorders a list.
pub fn drag(test: &mut Window, from: &str, to: &str, band: Band) {
    let start = super::point(test, from).unwrap_or_else(|| panic!("no label reads {from}"));
    let landing = super::point(test, to).unwrap_or_else(|| panic!("no label reads {to}"));
    let half = super::ROW_HEIGHT / 2.;
    let y = match band {
        Band::Top => landing.1 - half + 1.,
        Band::Middle => landing.1,
        Band::Bottom => landing.1 + half - 1.,
    };

    test.press_cursor(start);
    test.move_cursor((landing.0, y));
    test.release_cursor((landing.0, y));
}

/// Presses on a row and lets go over a point, for a landing that carries no words of its own.
pub fn drag_to(test: &mut Window, from: &str, to: (f64, f64)) {
    let start = super::point(test, from).unwrap_or_else(|| panic!("no label reads {from}"));

    test.press_cursor(start);
    test.move_cursor(to);
    test.release_cursor(to);
}

/// Drags from the head of one read box to past the end of another.
pub fn drag_between(test: &mut Window, boxes: &[[f32; 4]], (from, to): (usize, usize)) {
    let start = (
        boxes[from][0] as f64 + 0.5,
        (boxes[from][1] + boxes[from][3] / 2.0) as f64,
    );
    let end = (
        (boxes[to][0] + boxes[to][2]) as f64 - 8.0,
        (boxes[to][1] + boxes[to][3] / 2.0) as f64,
    );

    drag_points(test, start, end);
}

/// Presses at one point and lets go at another, stepping the pointer so a drag grows.
pub fn drag_points(test: &mut Window, start: (f64, f64), end: (f64, f64)) {
    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);

    for step in 1..=4 {
        let along = f64::from(step) / 4.0;

        test.move_cursor((
            start.0 + (end.0 - start.0) * along,
            start.1 + (end.1 - start.1) * along,
        ));
        test.inner.frame(0.0);
    }

    test.release_cursor(end);
    settle(test);
}

/// The band of a row a drag aims at: above it, on it, or below it.
#[derive(Clone, Copy)]
pub enum Band {
    Top,
    Middle,
    Bottom,
}
