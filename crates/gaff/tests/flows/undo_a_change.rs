use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, drag_between, eventually, press_keys, read_boxes, runner, seed,
    settle, shows, temp_dir,
};
use gaff::text::{Message, text};
use rune::{Key, KeyEvent, Mods};

#[test]
fn undo_restores_a_selection_removed_across_blocks() {
    shows(
        "Undo restores a removed selection across blocks as one step, whether it took the page or one block.",
    );

    let dir = temp_dir("editor-undo-blocks");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 2));
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");
    assert_eq!(test.inner.state.blocks.len(), 1);

    // Undo puts every removed block back in one step.
    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );
    assert_eq!(test.inner.state.blocks.len(), 3);
    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("alpha\n\nbeta\n\ngamma"),
        "undo did not put the previous selection back"
    );

    // Redo takes them away again, and a second undo restores them.
    press_keys(&mut test, "mod+shift+z".parse().expect("the redo chord"));
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );
    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("alpha\n\nbeta\n\ngamma")
    );

    // Removing one block also undoes as one step.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (1, 1));
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "alpha\n\ngamma");

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );
    assert_eq!(test.inner.state.blocks.len(), 3);
    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("beta"),
        "undo did not put the removed block's selection back"
    );

    // Undo keeps going past the restored selection into the typing before it.
    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "alpha\n\nbeta");

    // Enter closes a typing run, so it undoes as its own step before the words above it.
    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "alpha\n\nbeta");

    // It keeps walking back through the blocks that were typed in before that.
    for expected in ["alpha", "alpha", ""] {
        press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
        settle(&mut test);

        assert_eq!(support::markdown(&test.inner.state), expected);
    }

    drop(server);
}

#[test]
fn undo_history_restores_the_selection_the_typing_replaced() {
    shows("When undo walks back into typing, it restores the selection that typing replaced.");

    let dir = temp_dir("editor-undo-history-selection");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    let first = (
        boxes[0][0] as f64 + 12.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    test.click_cursor(first);
    settle(&mut test);

    // Select the whole first block in its field and type over it.
    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    test.write_text("X");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "X\n\ngamma");

    // Remove the second block and undo it.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (1, 1));
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "X");

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "X\n\ngamma");

    // The next undo walks into the typing over the first block's selection.
    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "alpha beta\n\ngamma");
    let block = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.edit.text == "alpha beta")
        .expect("the undone block");
    let (a, b) = (
        block.edit.anchor.min(block.edit.focus),
        block.edit.anchor.max(block.edit.focus),
    );

    assert_eq!(
        (a, b),
        (0, "alpha beta".len()),
        "undo collapsed the selection instead of putting it back"
    );

    drop(server);
}

#[test]
fn deleting_a_block_leaves_the_caret_inside_the_next_blocks_marks() {
    shows(
        "Deleting a block puts the caret at the next block's first visible word, inside its markdown marks.",
    );

    let dir = temp_dir("editor-delete-hidden-caret");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("**beta**");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 0));
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "**beta**");

    test.write_text("X");
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "**Xbeta**");

    drop(server);
}

#[test]
fn option_typing_replaces_a_selection_across_blocks() {
    shows(
        "A character typed with Option on a Mac or AltGr elsewhere replaces a cross-block selection.",
    );

    let dir = temp_dir("editor-option-type");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 1));

    let mods = if cfg!(target_os = "macos") {
        Mods {
            alt: true,
            ..Default::default()
        }
    } else {
        Mods {
            alt: true,
            ctrl: true,
            ..Default::default()
        }
    };

    test.inner.key(KeyEvent {
        key: Key::Text("é".into()),
        mods,
    });
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "é");

    drop(server);
}

#[test]
fn a_typed_word_replaces_a_selection_in_one_undo_step_and_redo_stays_current() {
    shows(
        "A typed word over a cross-block selection undoes in one step, and redo follows that new edit instead of replaying an older deletion.",
    );

    let dir = temp_dir("editor-word-undo");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 2));
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "");

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );
    let menu = eventually(
        &mut test,
        "the menu over the restored selection",
        |screen| {
            screen.contains(text(Message::TextBlock).as_ref())
                && screen.contains(text(Message::Bold).as_ref())
        },
    );
    assert!(menu.contains(text(Message::Bold).as_ref()), "{menu}");

    test.write_text("new");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "new");

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma",
        "the typed word did not undo as one step"
    );
    let menu = eventually(&mut test, "the menu over the undone selection", |screen| {
        screen.contains(text(Message::TextBlock).as_ref())
            && screen.contains(text(Message::Bold).as_ref())
    });
    assert!(menu.contains(text(Message::Bold).as_ref()), "{menu}");

    press_keys(&mut test, "mod+shift+z".parse().expect("the redo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "new",
        "redo replayed the older deletion"
    );

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "alpha\n\nbeta");

    drop(server);
}

#[test]
fn undo_steps_back_word_by_word_in_a_block() {
    shows(
        "Typing several words in one block leaves one undo step per word, so Cmd+Z walks back through them.",
    );

    let dir = temp_dir("editor-undo-words");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("one two three");
    settle(&mut test);

    for expected in ["one two ", "one ", ""] {
        press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
        settle(&mut test);

        assert_eq!(support::markdown(&test.inner.state), expected);
    }

    drop(server);
}

#[test]
fn redo_keeps_going_after_undoing_blocks() {
    shows(
        "Cmd+Shift+Z keeps redoing through the blocks that undo emptied, putting them back in order.",
    );

    let dir = temp_dir("editor-redo-blocks");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 2));
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "");

    press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );

    for expected in ["alpha\n\nbeta", "alpha\n\nbeta", "alpha", "alpha", ""] {
        press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
        settle(&mut test);
        assert_eq!(support::markdown(&test.inner.state), expected);
    }

    for expected in [
        "alpha",
        "alpha",
        "alpha\n\nbeta",
        "alpha\n\nbeta",
        "alpha\n\nbeta\n\ngamma",
    ] {
        press_keys(&mut test, "mod+shift+z".parse().expect("the redo chord"));
        settle(&mut test);
        assert_eq!(support::markdown(&test.inner.state), expected);
    }

    drop(server);
}
