use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, click_field, eventually, eventually_labels, press_keys, runner,
    seed, settle, shows, temp_dir,
};
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn the_pane_holds_one_editable_surface_and_a_reopen_keeps_the_text() {
    shows(
        "The document is one editable surface. Typing lands in the room, and a reopen keeps the text.",
    );

    let dir = temp_dir("editor");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);
    let mut test = runner(start.clone());

    let listed = eventually(&mut test, "the tree in the sidebar", |screen| {
        screen.contains("Work") && screen.contains("Plan")
    });
    assert!(
        !listed.contains(text(Message::NotAvailable).as_ref()),
        "{listed}"
    );

    // The pane takes the keyboard as soon as a document is open, so the first key writes.
    settle(&mut test);
    // A newline splits the block, and the block under it takes the keyboard a frame later, so
    // the flow waits the way a person's typing waits.
    test.write_text("# Ship it");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Hello");

    let typed = eventually(&mut test, "the typed text in the pane", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });
    // One surface: the line reads as the heading it typed, and the room keeps the mark.
    assert!(typed.contains("Ship it"), "{typed}");
    assert_eq!(support::markdown(&test.inner.state), "# Ship it\n\nHello");

    drop(test);

    let mut again = runner(start);

    let screen = eventually(&mut again, "the text after a reopen", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });
    assert!(screen.contains("Ship it"), "{screen}");
    assert_eq!(support::markdown(&again.inner.state), "# Ship it\n\nHello");

    drop(server);
}

#[test]
fn the_title_and_the_document_share_one_left_guide() {
    shows("The title and the document's text start on one left guide.");

    let dir = temp_dir("editor-guide");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Ship it");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Hello");

    eventually(&mut test, "the typed heading and line", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });

    let title = support::field_box(&mut test, text(Message::Title).as_ref()).expect("the title");
    let body =
        support::field_box(&mut test, text(Message::Document).as_ref()).expect("the document");

    assert!(
        (title.0 - body.0).abs() < 1.0,
        "the title stood off the document's guide: {title:?} against {body:?}"
    );

    drop(server);
}

#[test]
fn a_heading_and_a_line_read_as_paragraphs_in_the_pane() {
    shows("A typed heading and the line under it read as paragraphs in the pane.");

    let dir = temp_dir("editor-paragraphs");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Ship it");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Hello");

    eventually(&mut test, "the typed heading and line", |screen| {
        screen.contains("Ship it") && screen.contains("Hello")
    });

    let lines = support::paragraphs(&mut test);

    assert!(lines.iter().any(|line| line == "Ship it"), "{lines:?}");
    assert!(lines.iter().any(|line| line == "Hello"), "{lines:?}");
    assert!(
        lines.iter().all(|line| !line.starts_with('#')),
        "the heading's mark reached the pane: {lines:?}"
    );

    drop(server);
}

#[test]
fn the_pane_scrolls_to_the_lines_outside_the_window() {
    shows("A long document scrolls in the pane, so the lines under the window come into view.");

    let dir = temp_dir("editor-scroll");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);

    for n in 1..=30 {
        test.write_text(format!("line {n}"));
        test.press_key(Key::Enter);
        settle(&mut test);
    }

    eventually(&mut test, "the last line typed", |screen| {
        screen.contains("line 30")
    });

    // Typing at the bottom of a long document carries the pane with the caret.
    let seen = support::point(&mut test, "line 30").expect("the last line on screen");

    assert!(
        seen.1 < 700.0,
        "the last line ran past the window: {seen:?}"
    );

    // The wheel takes it back up to the first line.
    support::wheel(&mut test, (700.0, 400.0), 6000.0);
    settle(&mut test);

    let head = support::point(&mut test, "line 1").expect("the first line on screen");

    assert!(
        head.1 < 420.0,
        "the wheel did not take the pane back to its head: {head:?}"
    );

    drop(server);
}

#[test]
fn the_slash_menu_gives_a_line_its_block() {
    shows("A slash opens the block menu, and the block it picks lands on the line.");

    let dir = temp_dir("editor-slash");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("Ship it");

    eventually(&mut test, "the typed line", |screen| {
        screen.contains("Ship it")
    });

    // The slash opens the menu at the line's head, the query narrows it, and Enter takes the block.
    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/heading 2");

    eventually(&mut test, "the menu over the document", |screen| {
        screen.contains(text(Message::Heading(2)).as_ref())
    });

    test.press_key(Key::Enter);

    settle(&mut test);

    let sized = eventually(&mut test, "the heading in the pane", |screen| {
        screen.contains("Ship it")
    });
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "## Ship it");
    assert!(
        !sized.contains("## Ship it"),
        "the mark still shows: {sized}"
    );

    // The slash and its query went, and the same menu takes the block back off.
    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/text");

    eventually(&mut test, "the text block in the menu", |screen| {
        screen.contains(text(Message::TextBlock).as_ref())
    });
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "Ship it");

    // The line is still writable after the menu took the keyboard.
    click_field(&mut test, text(Message::Document).as_ref());
    settle(&mut test);
    test.write_text(" now");

    eventually(&mut test, "the words typed after the menu", |screen| {
        screen.contains("Ship it now")
    });

    // Moving the pick and then narrowing the query starts again at the top, so Enter picks Code.
    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/");
    settle(&mut test);

    for _ in 0..3 {
        test.press_key(Key::Down);
        settle(&mut test);
    }

    test.write_text("co");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);

    assert!(
        support::markdown(&test.inner.state).starts_with("```"),
        "the narrowed pick missed Code: {}",
        support::markdown(&test.inner.state)
    );

    drop(server);
}

#[test]
fn a_keystroke_at_the_start_of_a_heading_lands_after_its_mark() {
    shows("A heading keeps its mark when the caret goes to the start of the line.");

    let dir = temp_dir("editor-mark");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Title");

    eventually(&mut test, "the heading the person typed", |screen| {
        screen.contains("Title")
    });

    // Home puts the caret in front of the mark the person cannot see, and the pane settles it
    // after the mark before the next keystroke.
    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("X");

    let typed = eventually(&mut test, "the letter on the heading", |screen| {
        screen.contains("XTitle")
    });
    assert!(typed.contains("XTitle"), "{typed}");
    assert_eq!(support::markdown(&test.inner.state), "# XTitle");

    drop(server);
}

#[test]
fn the_caret_grows_with_the_heading_it_stands_on() {
    shows(
        "A heading's words make the caret as tall as the heading, and the line starts on the guide.",
    );

    let dir = temp_dir("editor-caret");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);

    let plain = support::caret_box(&mut test).expect("the caret on an empty line");

    test.write_text("#");
    settle(&mut test);

    let typed = support::caret_box(&mut test).expect("the caret after the hash");
    assert!(
        (typed[3] - plain[3]).abs() < 1.0,
        "a lone hash made the caret taller: {plain:?} then {typed:?}"
    );

    // The space turns the line into a heading, and the caret takes the heading's height.
    test.write_text(" ");
    settle(&mut test);

    // The heading's mark is hidden and its space draws as a zero-width space, so the empty line
    // measures at the heading's size: the caret on it is the heading's height and stands on the
    // guide.
    let heading = support::caret_box(&mut test).expect("the caret on the heading");
    assert!(
        (heading[0] - plain[0]).abs() < 1.0,
        "the caret on an empty heading stood off the guide: {plain:?} then {heading:?}"
    );
    assert!(
        heading[3] > plain[3] * 1.5,
        "an empty heading measured at the body's height: {plain:?} then {heading:?}"
    );

    // With words on it the heading starts on the text's guide and the caret keeps its height.
    test.write_text("Title");
    test.press_key(Key::Home);
    settle(&mut test);

    let worded = support::caret_box(&mut test).expect("the caret at the head of the heading");
    assert!(
        (worded[0] - plain[0]).abs() < 1.0,
        "the heading's words started off the guide: {worded:?} against {plain:?}"
    );
    assert!(
        (worded[3] - heading[3]).abs() < 1.0,
        "the caret changed height under the heading's words: {heading:?} then {worded:?}"
    );

    drop(server);
}

#[test]
fn an_empty_heading_names_itself_until_backspace_takes_the_block_off() {
    shows(
        "An empty block shows its own name faintly, and Backspace on it turns the line back to text.",
    );

    let dir = temp_dir("editor-placeholder");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);

    // The mark lands the heading, and the empty line names the block it now is.
    test.write_text("# ");
    settle(&mut test);

    assert_eq!(test.inner.state.blocks[0].kind.name(), "heading1");
    assert!(test.inner.state.blocks[0].edit.text.trim().is_empty());
    assert_eq!(support::markdown(&test.inner.state), "");
    // The empty block shows its own name in the pane until a word lands.
    let empty = eventually(&mut test, "the block's own name", |screen| {
        screen.contains(text(Message::Heading(1)).as_ref())
    });
    assert!(
        empty.contains(text(Message::Heading(1)).as_ref()),
        "{empty}"
    );

    // The name stands where the heading's words will stand: on the caret's guide, its box the
    // height of the line the caret is in.
    let caret = support::caret_box(&mut test).expect("the caret on the empty heading");
    let hint = support::label_box(&mut test, text(Message::Heading(1)).as_ref())
        .expect("the name the block shows");
    let middle = |top: f32, height: f32| top + height / 2.0;

    assert!(
        (hint[0] - caret[0]).abs() < 1.0,
        "the name stood off the guide: caret {caret:?}, name {hint:?}"
    );
    assert!(
        (middle(hint[1], hint[3]) - middle(caret[1], caret[3])).abs() <= 2.0,
        "the name stood off the line the caret is in: caret {caret:?}, name {hint:?}"
    );
    assert!(
        hint[3] > caret[3] * 0.8,
        "the name drew smaller than the block it names: caret {caret:?}, name {hint:?}"
    );

    // Words take the placeholder's place.
    test.write_text("Title");

    let typed = eventually(&mut test, "the words in the heading", |screen| {
        screen.contains("Title") && !screen.contains(text(Message::Heading(1)).as_ref())
    });
    assert_eq!(support::markdown(&test.inner.state), "# Title");
    assert_eq!(test.inner.state.synced.len(), 1);
    assert!(
        !typed.contains(text(Message::Heading(1)).as_ref()),
        "{typed}"
    );

    // Erasing every word brings the name back, and the block is still a heading.
    for _ in 0..5 {
        test.press_key(Key::Backspace);
    }

    settle(&mut test);

    assert_eq!(test.inner.state.blocks[0].kind.name(), "heading1");
    assert_eq!(support::markdown(&test.inner.state), "");
    // Erased back to the placeholder, the empty heading stays in the room as a blank block.
    assert_eq!(test.inner.state.synced.len(), 1);
    assert_eq!(test.inner.state.synced[0].kind, "heading1");
    assert_eq!(test.inner.state.synced[0].text, "");
    eventually(&mut test, "the block's own name again", |screen| {
        screen.contains(text(Message::Heading(1)).as_ref())
    });

    // One more Backspace takes the block off the line and leaves a text line behind.
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");
    support::eventually(&mut test, "the plain line", |screen| {
        !screen.contains(text(Message::Heading(1)).as_ref())
    });

    drop(server);
}

#[test]
fn a_backspace_on_an_empty_block_keeps_the_lines_under_it() {
    shows("An empty heading stays as a blank block, and Backspace on it keeps the lines below.");

    let dir = temp_dir("editor-drop-block");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);

    // Enter starts the block under para, and a heading lands on it.
    test.write_text("para");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("# ");

    eventually(&mut test, "the block's own name", |screen| {
        screen.contains(text(Message::Heading(1)).as_ref())
    });
    assert_eq!(
        test.inner
            .state
            .blocks
            .iter()
            .map(|b| b.kind.name())
            .collect::<Vec<_>>(),
        ["text", "heading1"]
    );

    // Backspace takes the block off the line and leaves a text line behind.
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(test.inner.state.blocks[1].kind.name(), "text");
    assert_eq!(support::markdown(&test.inner.state), "para");

    test.write_text("rest");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "para\n\nrest");

    // A heading typed and left behind stays as a blank block, and its mark stays out of markdown.
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("## ");
    settle(&mut test);
    assert_eq!(test.inner.state.blocks[2].kind.name(), "heading2");
    test.press_key(Key::Up);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "para\n\nrest");
    assert_eq!(test.inner.state.blocks.len(), 3);
    assert_eq!(test.inner.state.blocks[2].kind.name(), "heading2");

    drop(server);
}

#[test]
fn an_empty_block_changes_with_the_mark_typed_on_it() {
    shows("On a block with no words, another mark turns it into that block.");

    let dir = temp_dir("editor-reblock");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# ");

    eventually(&mut test, "the heading's name", |screen| {
        screen.contains(text(Message::Heading(1)).as_ref())
    });

    // A second-level heading typed on the empty heading replaces its mark.
    test.write_text("## ");

    eventually(&mut test, "the second heading's name", |screen| {
        screen.contains(text(Message::Heading(2)).as_ref())
    });
    settle(&mut test);
    assert_eq!(test.inner.state.blocks[0].kind.name(), "heading2");
    assert!(test.inner.state.blocks[0].edit.text.trim().is_empty());

    // A bullet typed on it does the same.
    test.write_text("- ");

    eventually(&mut test, "the list's name", |screen| {
        screen.contains(text(Message::BulletedList).as_ref())
    });
    settle(&mut test);
    assert_eq!(test.inner.state.blocks[0].kind.name(), "bullet");
    assert!(test.inner.state.blocks[0].edit.text.trim().is_empty());

    // A word on the line ends the changing: the mark stays and the word lands after it.
    test.write_text("item");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "- item");

    drop(server);
}

#[test]
fn enter_leaves_a_blank_line_between_blocks() {
    shows("Enter ends a block with a blank line under it, so each block stands apart.");

    let dir = temp_dir("editor-enter");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("words");
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "# Head\n\nwords");

    drop(server);
}

#[test]
fn enter_splits_again_from_the_line_it_just_made() {
    shows("Enter makes a new line, and Enter again makes another.");

    let dir = temp_dir("editor-enter-twice");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);
    let mut test = runner(start.clone());

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        test.inner
            .state
            .blocks
            .iter()
            .map(|block| block.edit.text.clone())
            .collect::<Vec<_>>(),
        ["one", "", ""]
    );
    test.write_text("two");
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "one\n\n\ntwo");

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    assert_eq!(test.inner.selected_text().as_deref(), Some("one\n\n\ntwo"));

    drop(test);
    let mut again = runner(start);
    eventually(&mut again, "the blank block after a reopen", |screen| {
        screen.contains("one") && screen.contains("two")
    });
    settle(&mut again);
    assert_eq!(
        again
            .inner
            .state
            .blocks
            .iter()
            .map(|block| block.edit.text.clone())
            .collect::<Vec<_>>(),
        ["one", "", "two"]
    );

    drop(server);
}

#[test]
fn three_dashes_become_a_divider_and_keep_even_air() {
    shows(
        "Three dashes turn the line into a divider with equal air above and below, and typing carries on under it.",
    );

    let dir = temp_dir("editor-divider");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("Above");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("---");

    eventually_labels(&mut test, "the divider", |labels| {
        labels.contains(text(Message::Divider).as_ref())
    });
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "Above\n\n---");

    test.write_text("Below");
    settle(&mut test);
    eventually(&mut test, "the words under the divider", |screen| {
        screen.contains("Below")
    });

    let above = support::block_text_box(&mut test, "Above").expect("the words above the divider");
    let below = support::block_text_box(&mut test, "Below").expect("the words below the divider");
    let rule = support::box_of(&mut test, text(Message::Divider).as_ref());
    let rule = rule.expect("the divider line");
    let gap_above = rule.1 - (f64::from(above[1]) + f64::from(above[3]));
    let gap_below = f64::from(below[1]) - (rule.1 + rule.2);

    assert!(
        (gap_above - gap_below).abs() < 2.0,
        "the divider sat {gap_above} px under the words above and {gap_below} px over the words below"
    );

    test.press_key(Key::Home);
    settle(&mut test);
    test.press_key(Key::Backspace);
    settle(&mut test);
    eventually(
        &mut test,
        "the words left after the divider goes",
        |screen| {
            screen.contains("Above")
                && screen.contains("Below")
                && !screen.contains(text(Message::Divider).as_ref())
        },
    );
    assert_eq!(support::markdown(&test.inner.state), "Above\n\nBelow");

    drop(server);
}
