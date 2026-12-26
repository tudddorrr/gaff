use crate::support;

use crate::support::{
    Server, begin, boxes_by_key, eventually, keyboard_on, press_keys, runner, seed, settle, shows,
    temp_dir, when,
};
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn the_find_bar_counts_matches_steps_through_them_and_keeps_the_query() {
    shows(
        "Cmd+F opens find over the document, counts every visible match, steps through them, and Escape closes it.",
    );

    let dir = temp_dir("find-steps");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("The release table is here.");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Two tables stand here.");
    settle(&mut test);

    let find: rune::Chord = "mod+f".parse().expect("the find chord");

    press_keys(&mut test, find);
    settle(&mut test);
    keyboard_on(&mut test, "find-query", "the find query field");

    test.write_text("table");
    eventually(&mut test, "the match count after typing", |screen| {
        screen.contains("1 of 2")
    });

    test.press_key(Key::Enter);
    eventually(&mut test, "the second match", |screen| {
        screen.contains("2 of 2")
    });

    test.press_key(Key::Enter);
    eventually(&mut test, "the wrapped first match", |screen| {
        screen.contains("1 of 2")
    });

    press_keys(
        &mut test,
        "shift+enter".parse().expect("the previous chord"),
    );
    eventually(&mut test, "the wrapped previous match", |screen| {
        screen.contains("2 of 2")
    });

    press_keys(&mut test, find);
    settle(&mut test);
    assert!(
        !support::screen(&mut test).contains("2 of 2"),
        "Cmd+F did not put the find bar away"
    );

    press_keys(&mut test, find);
    eventually(&mut test, "the kept query and count", |screen| {
        screen.contains("1 of 2")
    });
    keyboard_on(&mut test, "find-query", "the find query field again");

    test.press_key(Key::Escape);
    settle(&mut test);
    assert!(
        !support::screen(&mut test).contains("1 of 2"),
        "Escape did not put the find bar away"
    );

    press_keys(&mut test, "mod+k".parse().expect("the palette chord"));
    settle(&mut test);
    assert!(test.inner.state.searching, "the palette did not open");

    press_keys(&mut test, find);
    settle(&mut test);
    assert!(test.inner.state.searching, "Cmd+F closed the palette");
    assert!(
        !test.inner.state.find_open,
        "Cmd+F opened find under the palette"
    );
    test.press_key(Key::Escape);
    settle(&mut test);

    drop(server);
}

#[test]
fn find_brings_a_match_below_the_window_into_view() {
    shows("Find scrolls a match beyond the window back into view.");

    let dir = temp_dir("find-scroll");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("needle");
    test.press_key(Key::Enter);
    settle(&mut test);

    for n in 1..=32 {
        test.write_text(format!("line {n}"));
        test.press_key(Key::Enter);
        settle(&mut test);
    }

    eventually(&mut test, "the last line", |screen| {
        screen.contains("line 32")
    });

    press_keys(&mut test, "mod+f".parse().expect("the find chord"));
    settle(&mut test);
    keyboard_on(&mut test, "find-query", "the find query field");
    test.write_text("needle");
    eventually(&mut test, "the match count", |screen| {
        screen.contains("1 of 1")
    });

    when(&mut test, "the needle in the window", |test| {
        support::point(test, "needle")
            .filter(|(_, y)| *y >= f64::from(gaff::theme::TOPBAR) && *y <= 720.)
    });

    drop(server);
}

#[test]
fn find_prefills_selected_words_as_its_query() {
    shows("Selected words open the find bar as its query.");

    let dir = temp_dir("find-selection");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha beta");
    settle(&mut test);

    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);

    press_keys(&mut test, "mod+f".parse().expect("the find chord"));
    let seen = eventually(&mut test, "the prefilled match", |screen| {
        screen.contains("1 of 1")
    });
    assert!(seen.contains("alpha beta"), "{seen}");
    assert_eq!(
        support::field_text(&mut test, text(Message::FindInDocument).as_ref()).as_deref(),
        Some("alpha beta"),
        "the find field did not open on the selected words"
    );

    drop(server);
}

#[test]
fn find_replaces_one_match_then_every_match_and_each_undoes_as_one_step() {
    shows(
        "Replace changes the current match and advances, Replace all changes every match, and each action undoes as one step.",
    );

    let dir = temp_dir("find-replace");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("table and tables");
    settle(&mut test);

    press_keys(&mut test, "mod+f".parse().expect("the find chord"));
    settle(&mut test);
    keyboard_on(&mut test, "find-query", "the find query field");
    test.write_text("table");
    eventually(&mut test, "the match count", |screen| {
        screen.contains("1 of 2")
    });

    let (x, y, w, h) = boxes_by_key(&mut test, "find-replace-toggle")
        .into_iter()
        .next()
        .expect("the replace toggle");
    test.click_cursor((x + w / 2.0, y + h / 2.0));
    settle(&mut test);
    keyboard_on(&mut test, "find-replace", "the replace field");
    test.write_text("grid");
    settle(&mut test);

    test.press_key(Key::Enter);
    let replaced = eventually(&mut test, "the single replacement toast", |screen| {
        screen.contains("Replaced 1 match") && screen.contains(text(Message::Undo).as_ref())
    });
    assert!(replaced.contains("grid and tables"), "{replaced}");
    assert_eq!(support::markdown(&test.inner.state), "grid and tables");
    assert!(
        !test.inner.state.find_open,
        "replace left the find bar open"
    );

    support::press_label(&mut test, text(Message::Undo).as_ref());
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "table and tables");
    assert!(
        !support::screen(&mut test).contains("Replaced 1 match"),
        "Undo left the replacement toast standing"
    );

    press_keys(&mut test, "mod+f".parse().expect("the find chord"));
    eventually(&mut test, "the reopened count", |screen| {
        screen.contains("1 of 2")
    });

    let (x, y, w, h) = boxes_by_key(&mut test, "find-replace-toggle")
        .into_iter()
        .next()
        .expect("the replace toggle");
    test.click_cursor((x + w / 2.0, y + h / 2.0));
    settle(&mut test);

    support::press_label(&mut test, text(Message::ReplaceAll).as_ref());
    let replaced = eventually(&mut test, "every match replaced", |screen| {
        screen.contains("Replaced 2 matches")
    });
    assert!(replaced.contains("grid and grids"), "{replaced}");
    assert_eq!(support::markdown(&test.inner.state), "grid and grids");
    assert!(
        !test.inner.state.find_open,
        "Replace all left the find bar open"
    );

    support::press_label(&mut test, text(Message::Undo).as_ref());
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "table and tables",
        "Undo did not put every replaced match back in one step"
    );

    drop(server);
}
