use crate::support;

use std::path::Path;

use crate::support::{
    Server, answers, begin, click_field, eventually, press_label, runner, settle, shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::screen::Mark;
use gaff::sync;
use gaff::text::{Message, text};
use rune::{Key, KeyEvent, Mods};

fn seed(dir: &Path) -> (String, UserId) {
    let published = discovery::resolve(None, dir).expect("the server published itself");
    let base = published.http.clone();
    let user = published.user.clone().expect("a published user");

    sync::runtime().block_on(async {
        http::folders::create(&base, "Work", None)
            .await
            .expect("a new folder");
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    (base, user)
}

#[test]
fn the_pane_holds_one_editable_surface_and_a_reopen_keeps_the_text() {
    shows(
        "The document is one editable surface. Typing lands in the room, and a reopen keeps the text.",
    );

    let dir = temp_dir("editor");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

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

    // The title's words and the document's words stand on one left guide.
    let title = support::field_box(&mut test, text(Message::Title).as_ref()).expect("the title");
    let body =
        support::field_box(&mut test, text(Message::Document).as_ref()).expect("the document");

    assert!(
        (title.0 - body.0).abs() < 1.0,
        "the title stood off the document's guide: {title:?} against {body:?}"
    );

    let lines = support::paragraphs(&mut test);

    assert!(lines.iter().any(|line| line == "Ship it"), "{lines:?}");
    assert!(lines.iter().any(|line| line == "Hello"), "{lines:?}");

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
fn the_pane_scrolls_to_the_lines_outside_the_window() {
    shows("A long document scrolls in the pane, so the lines under the window come into view.");

    let dir = temp_dir("editor-scroll");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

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

    let last = eventually(&mut test, "the last line typed", |screen| {
        screen.contains("line 30")
    });
    let _ = last;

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

    sync::runtime().block_on(answers(&dir));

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
        screen.contains("Heading 2")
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
        screen.contains("Text")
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

    sync::runtime().block_on(answers(&dir));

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

    sync::runtime().block_on(answers(&dir));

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
fn a_selection_opens_the_menu_that_marks_and_shapes_it() {
    shows(
        "A selection opens a menu: a mark wraps the words, and a press again takes the mark off.",
    );

    let dir = temp_dir("editor-menu");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha beta");

    eventually(&mut test, "the typed line", |screen| {
        screen.contains("alpha beta")
    });

    // Select "alpha" from the head of the line.
    test.press_key(Key::Home);
    settle(&mut test);

    for _ in 0..5 {
        test.press_shift(Key::Right);
    }

    settle(&mut test);

    let menu = eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Bold).as_ref())
    });
    assert!(menu.contains(text(Message::TextBlock).as_ref()), "{menu}");

    press_label(&mut test, text(Message::Bold).as_ref());
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "**alpha** beta");

    drop(server);
}

#[test]
fn an_empty_heading_names_itself_until_backspace_takes_the_block_off() {
    shows(
        "An empty block shows its own name faintly, and Backspace on it turns the line back to text.",
    );

    let dir = temp_dir("editor-placeholder");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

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
    // An empty block stays out of the room until a word lands.
    assert!(test.inner.state.synced.is_empty());
    let empty = eventually(&mut test, "the block's own name", |screen| {
        screen.contains(text(Message::Heading(1)).as_ref())
    });
    assert!(empty.contains("Heading 1"), "{empty}");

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
        screen.contains("Title") && !screen.contains("Heading 1")
    });
    assert_eq!(support::markdown(&test.inner.state), "# Title");
    assert_eq!(test.inner.state.synced.len(), 1);
    assert!(!typed.contains("Heading 1"), "{typed}");

    // Erasing every word brings the name back, and the block is still a heading.
    for _ in 0..5 {
        test.press_key(Key::Backspace);
    }

    settle(&mut test);

    assert_eq!(test.inner.state.blocks[0].kind.name(), "heading1");
    assert_eq!(support::markdown(&test.inner.state), "");
    // Erased back to the placeholder, the heading leaves the room again.
    assert!(test.inner.state.synced.is_empty());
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
    shows(
        "An empty heading lives only while the caret is in it, and Backspace on it keeps the lines below.",
    );

    let dir = temp_dir("editor-drop-block");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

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

    // A heading typed and left behind is no block in the room.
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("## ");
    settle(&mut test);
    assert_eq!(test.inner.state.blocks[2].kind.name(), "heading2");
    test.press_key(Key::Up);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "para\n\nrest");
    assert_eq!(test.inner.state.blocks.len(), 2);

    drop(server);
}

#[test]
fn an_empty_block_changes_with_the_mark_typed_on_it() {
    shows("On a block with no words, another mark turns it into that block.");

    let dir = temp_dir("editor-reblock");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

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

    sync::runtime().block_on(answers(&dir));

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
fn a_drag_selects_across_blocks_and_a_click_returns_the_caret() {
    shows(
        "A drag runs across blocks as one run of text, and a click puts the caret back in a block.",
    );

    let dir = temp_dir("editor-select");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "# Head\n\nalpha beta\n\ngamma delta"
    );

    // A press in the room under the blocks takes the keyboard out of them, so every block draws
    // as text the selection group holds.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    assert_eq!(test.inner.state.focused_block, None);

    let mut boxes: Vec<[f32; 4]> = test
        .inner
        .elements()
        .into_iter()
        .filter(|info| {
            info.key
                .as_deref()
                .is_some_and(|key| key.starts_with("read-"))
        })
        .map(|info| info.rect)
        .collect();
    boxes.sort_by(|one, other| one[1].total_cmp(&other[1]));

    assert_eq!(boxes.len(), 3, "the blocks did not draw as text: {boxes:?}");

    let start = (
        boxes[0][0] as f64 + 6.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    let end = (
        (boxes[2][0] + boxes[2][2]) as f64 - 6.0,
        (boxes[2][1] + boxes[2][3] / 2.0) as f64,
    );

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);

    for step in 1..=4 {
        let along = f64::from(step) / 4.0;
        let at = (
            start.0 + (end.0 - start.0) * along,
            start.1 + (end.1 - start.1) * along,
        );

        test.move_cursor(at);
        test.inner.frame(0.0);
    }

    test.release_cursor(end);
    test.inner.frame(0.0);

    let picked = test
        .inner
        .selected_text()
        .expect("a selection across blocks");

    assert!(picked.starts_with("Head\n"), "{picked:?}");
    assert!(picked.contains("alpha beta"), "{picked:?}");
    assert!(picked.contains("gamma"), "{picked:?}");

    // With no field holding the keyboard, the select-all chord takes every block, and copying
    // takes them with a blank line between them.
    test.inner.key(KeyEvent {
        key: Key::Command('a'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    });
    test.inner.frame(0.0);

    let whole = test.inner.selected_text().expect("every block selected");
    assert_eq!(whole, "Head\n\nalpha beta\n\ngamma delta");

    test.inner.key(KeyEvent {
        key: Key::Command('c'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    });
    test.inner.frame(0.0);

    // A click in a block puts the keyboard back in that block, at the spot pressed.
    let middle = (
        boxes[1][0] as f64 + 30.0,
        (boxes[1][1] + boxes[1][3] / 2.0) as f64,
    );

    test.click_cursor(middle);
    settle(&mut test);

    let alpha = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.edit.text == "alpha beta")
        .expect("the middle block");
    let alpha_id = alpha.id.clone();
    let caret = alpha.edit.focus;

    assert_eq!(
        test.inner.state.focused_block.as_deref(),
        Some(alpha_id.as_str())
    );
    assert!(
        caret > 0 && caret < "alpha beta".len(),
        "the caret did not land where the press did: {caret}"
    );

    test.press_key(Key::Home);
    test.write_text("one ");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "# Head\n\none alpha beta\n\ngamma delta"
    );

    drop(server);
}

#[test]
fn a_drag_that_starts_in_the_edited_block_selects_across_blocks() {
    shows(
        "A drag that starts in the block the keyboard is in still runs across the blocks below it.",
    );

    let dir = temp_dir("editor-select-edited");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    let gamma = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.edit.text == "gamma delta")
        .expect("the last block");
    assert_eq!(
        test.inner.state.focused_block.as_deref(),
        Some(gamma.id.as_str())
    );

    let mut boxes: Vec<[f32; 4]> = test
        .inner
        .elements()
        .into_iter()
        .filter(|info| {
            info.key
                .as_deref()
                .is_some_and(|key| key.starts_with("read-"))
        })
        .map(|info| info.rect)
        .collect();
    boxes.sort_by(|one, other| one[1].total_cmp(&other[1]));

    assert_eq!(
        boxes.len(),
        3,
        "the blocks did not draw a read text: {boxes:?}"
    );

    // The edited block draws its read text over its field, on the field's box.
    let field = test
        .inner
        .elements()
        .into_iter()
        .find(|info| info.key.as_deref() == Some(format!("block-{}", gamma.id).as_str()))
        .expect("the edited block's field")
        .rect;

    assert!(
        (boxes[2][0] - field[0]).abs() < 0.5
            && (boxes[2][1] - field[1]).abs() < 0.5
            && (boxes[2][2] - field[2]).abs() < 0.5
            && (boxes[2][3] - field[3]).abs() < 0.5,
        "the read text stood off the field it covers: {:?} against {field:?}",
        boxes[2]
    );

    // Drag from inside the edited block up into the line above.
    let start = (
        boxes[2][0] as f64 + 70.0,
        (boxes[2][1] + boxes[2][3] / 2.0) as f64,
    );
    let end = (
        boxes[1][0] as f64 + 30.0,
        (boxes[1][1] + boxes[1][3] / 2.0) as f64,
    );

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);

    for step in 1..=4 {
        let along = f64::from(step) / 4.0;
        let at = (
            start.0 + (end.0 - start.0) * along,
            start.1 + (end.1 - start.1) * along,
        );

        test.move_cursor(at);
        test.inner.frame(0.0);
    }

    test.release_cursor(end);
    settle(&mut test);

    let picked = test
        .inner
        .selected_text()
        .expect("a selection across blocks");

    assert!(picked.contains("beta"), "{picked:?}");
    assert!(picked.contains("\n\n"), "{picked:?}");
    assert!(picked.contains("gamma"), "{picked:?}");
    assert_eq!(
        support::markdown(&test.inner.state),
        "# Head\n\nalpha beta\n\ngamma delta"
    );
    assert_eq!(
        test.inner.state.focused_block, None,
        "the keyboard stayed in the field the press started on"
    );

    drop(server);
}

#[test]
fn a_mouse_selection_in_a_block_belongs_to_its_field() {
    shows(
        "A drag or a double-click in a block selects in its field, so the marks menu answers it.",
    );

    let dir = temp_dir("editor-select-field");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    let mut boxes = read_boxes(&mut test);
    let last = boxes.pop().expect("the last read text");

    // A drag inside the edited block selects in its field, not across the document.
    let start = (last[0] as f64 + 4.0, (last[1] + last[3] / 2.0) as f64);
    let end = (last[0] as f64 + 42.0, start.1);

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor(end);
    test.inner.frame(0.0);
    test.release_cursor(end);
    settle(&mut test);

    let gamma = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.edit.text == "gamma delta")
        .expect("the edited block");
    let gamma_id = gamma.id.clone();
    let (a, b) = (
        gamma.edit.anchor.min(gamma.edit.focus),
        gamma.edit.anchor.max(gamma.edit.focus),
    );

    assert_eq!(
        test.inner.state.focused_block.as_deref(),
        Some(gamma_id.as_str())
    );
    assert!(a < b, "the drag left no selection in the field: {a}..{b}");
    assert!(
        "gamma delta".starts_with(&gamma.edit.text[a..b]),
        "the field selection left the block: {:?}",
        &gamma.edit.text[a..b]
    );
    assert_eq!(
        test.inner.selected_text(),
        None,
        "the document kept a selection of its own"
    );

    let menu = eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Bold).as_ref())
    });
    assert!(menu.contains(text(Message::TextBlock).as_ref()), "{menu}");

    press_label(&mut test, text(Message::Bold).as_ref());
    settle(&mut test);

    let marked = test.inner.state.blocks[1].edit.text.clone();
    assert!(
        marked.starts_with("**"),
        "the mark missed the words: {marked}"
    );

    // A double-click on a read block selects the word in its field.
    let first = boxes[0];
    let at = (first[0] as f64 + 12.0, (first[1] + first[3] / 2.0) as f64);

    test.move_cursor(at);
    test.click_cursor(at);
    test.click_cursor(at);
    settle(&mut test);

    let alpha = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.edit.text == "alpha beta")
        .expect("the first block");

    assert_eq!(
        test.inner.state.focused_block.as_deref(),
        Some(alpha.id.as_str()),
        "the double-click did not take the keyboard into the block"
    );

    let (a, b) = (
        alpha.edit.anchor.min(alpha.edit.focus),
        alpha.edit.anchor.max(alpha.edit.focus),
    );

    assert_eq!(
        &alpha.edit.text[a..b],
        "alpha",
        "the double-click selected {:?}",
        &alpha.edit.text[a..b]
    );

    drop(server);
}

fn read_boxes(test: &mut support::Window) -> Vec<[f32; 4]> {
    test.sync_and_update();

    let mut boxes: Vec<[f32; 4]> = test
        .inner
        .elements()
        .into_iter()
        .filter(|info| {
            info.key
                .as_deref()
                .is_some_and(|key| key.starts_with("read-"))
        })
        .map(|info| info.rect)
        .collect();
    boxes.sort_by(|one, other| one[1].total_cmp(&other[1]));

    boxes
}

#[test]
fn the_pointer_layer_covers_the_field_of_every_block() {
    shows(
        "The read text a press lands on sits on the field of every kind of block, wrapped or not.",
    );

    let dir = temp_dir("editor-layer");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("word ".repeat(60).trim_end());
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("- item one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("> quoted line");
    settle(&mut test);

    let ids: Vec<String> = test
        .inner
        .state
        .blocks
        .iter()
        .map(|block| block.id.clone())
        .collect();

    assert_eq!(ids.len(), 4, "the document did not take four blocks");

    for id in &ids {
        let read_key = format!("read-{id}");
        let field_key = format!("block-{id}");
        let read = support::boxes_by_key(&mut test, &read_key)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no read text for {id}"));
        let at = (read.0 + 12.0, read.1 + read.3 / 2.0);

        test.click_cursor(at);
        settle(&mut test);

        let read = support::boxes_by_key(&mut test, &read_key)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no read text for {id}"));
        let field = support::boxes_by_key(&mut test, &field_key)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no field for {id}"));

        assert!(
            (read.0 - field.0).abs() < 0.5
                && (read.1 - field.1).abs() < 0.5
                && (read.2 - field.2).abs() < 0.5
                && (read.3 - field.3).abs() < 0.5,
            "{id}: the read text [{read:?}] stood off its field [{field:?}]"
        );
    }

    drop(server);
}

#[test]
fn a_selection_across_blocks_opens_the_menu_as_one_or_more_types() {
    shows(
        "A selection across blocks opens the menu too. It names the kind when the blocks share one, and Multiple types when they differ, and a pick shapes every block.",
    );

    let dir = temp_dir("editor-multi-menu");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    // Out of the blocks, so every block draws as text the pointer can drag across.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 3, "the blocks did not draw as text: {boxes:?}");

    // Across two text blocks the head names their shared kind. The menu waits a moment after
    // the selection settles, so it is not there right away.
    drag_between(&mut test, &boxes, (1, 2));

    let early = support::screen(&mut test);
    assert!(
        !early.contains(text(Message::Bold).as_ref()),
        "the menu came up before the selection settled: {early}"
    );

    let menu = eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Bold).as_ref())
    });
    assert!(menu.contains(text(Message::TextBlock).as_ref()), "{menu}");
    assert!(
        !menu.contains(text(Message::MultipleTypes).as_ref()),
        "{menu}"
    );

    // A press on the empty room clears the selection and its menu.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    // Across a heading and a text block the head says Multiple types.
    drag_between(&mut test, &boxes, (0, 1));

    let menu = eventually(&mut test, "the menu over the mixed selection", |screen| {
        screen.contains(text(Message::MultipleTypes).as_ref())
            && screen.contains(text(Message::Bold).as_ref())
    });
    assert!(
        menu.contains(text(Message::MultipleTypes).as_ref()),
        "{menu}"
    );

    press_label(&mut test, text(Message::Bold).as_ref());
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "# **Head**\n\n**alpha beta**\n\ngamma delta"
    );

    // A pointer over the block row opens the list of blocks beside the menu, and the menu stands.
    let row = support::point_by_label(&mut test, text(Message::MultipleTypes).as_ref())
        .expect("the block row");
    test.move_cursor(row);
    settle(&mut test);

    let beside = eventually(&mut test, "the block list beside the menu", |screen| {
        screen.contains(text(Message::Heading(2)).as_ref())
    });
    assert!(
        beside.contains(text(Message::Bold).as_ref()),
        "the list replaced the menu: {beside}"
    );

    press_label(&mut test, text(Message::Heading(2)).as_ref());
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "## **Head**\n\n## **alpha beta**\n\ngamma delta"
    );

    drop(server);
}

// Drags from the head of one read box to past the end of another.
fn drag_between(test: &mut support::Window, boxes: &[[f32; 4]], (from, to): (usize, usize)) {
    let start = (
        boxes[from][0] as f64 + 0.5,
        (boxes[from][1] + boxes[from][3] / 2.0) as f64,
    );
    let end = (
        (boxes[to][0] + boxes[to][2]) as f64 - 8.0,
        (boxes[to][1] + boxes[to][3] / 2.0) as f64,
    );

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

#[test]
fn the_formatting_marks_shape_the_selection_in_every_block() {
    shows(
        "Bold, italic, underline, strikethrough, code, link and clear formatting each shape the selected words, from the menu or the keyboard.",
    );

    let dir = temp_dir("editor-marks");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);

    for (index, word) in ["alpha", "beta", "gamma", "delta", "echo"]
        .into_iter()
        .enumerate()
    {
        if index > 0 {
            test.press_key(Key::Enter);
            settle(&mut test);
        }

        test.write_text(word);
    }

    settle(&mut test);
    // Out of the blocks, so every block draws as text the pointer can drag across.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 5, "the blocks did not draw as text: {boxes:?}");

    // A selection of one block drags the same way as a selection across blocks.
    let pick = |test: &mut support::Window, boxes: &[[f32; 4]], at: usize| {
        drag_between(test, boxes, (at, at));
    };

    // Bold from its chord.
    pick(&mut test, &boxes, 0);
    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Bold).as_ref())
    });
    let menu_x = |test: &mut support::Window| {
        test.inner
            .elements()
            .into_iter()
            .find(|info| info.key.as_deref() == Some("menu-turn"))
            .map(|info| info.rect[0])
            .expect("the menu")
    };
    let placed = menu_x(&mut test);
    let bold: rune::Chord = "mod+b".parse().expect("the bold chord");
    support::press_keys(&mut test, bold);
    settle(&mut test);
    assert_eq!(
        menu_x(&mut test),
        placed,
        "a mark widened the selection and the menu moved with it"
    );
    assert!(
        support::markdown(&test.inner.state).starts_with("**alpha**"),
        "{}",
        support::markdown(&test.inner.state)
    );
    assert!(test.inner.state.marked(Mark::Bold));
    assert!(!test.inner.state.marked(Mark::Italic));

    // Italic on the bold word stacks both marks and both stay in use.
    let italic: rune::Chord = "mod+i".parse().expect("the italic chord");
    support::press_keys(&mut test, italic);
    settle(&mut test);
    assert!(
        support::markdown(&test.inner.state).starts_with("***alpha***"),
        "{}",
        support::markdown(&test.inner.state)
    );
    assert!(test.inner.state.marked(Mark::Bold));
    assert!(test.inner.state.marked(Mark::Italic));

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    // Underline and strikethrough from the menu.
    pick(&mut test, &boxes, 1);
    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Underline).as_ref())
    });
    // A pointer resting on a mark's button names it and the chord it answers.
    let at =
        support::point_by_label(&mut test, text(Message::Bold).as_ref()).expect("the bold button");
    test.move_cursor(at);

    let mut tip = None;

    for _ in 0..12 {
        test.poll(
            std::time::Duration::from_millis(20),
            std::time::Duration::from_millis(150),
        );

        if let Some(shown) = test.inner.help_tooltip() {
            tip = Some(shown.0.to_string());

            break;
        }
    }

    let tip = tip.expect("the mark's tooltip");
    assert!(tip.starts_with("Bold"), "the tooltip read {tip:?}");
    assert!(
        tip.len() > "Bold".len(),
        "the tooltip lost its chord: {tip:?}"
    );
    test.move_cursor((700.0, 600.0));

    press_label(&mut test, text(Message::Underline).as_ref());
    settle(&mut test);
    press_label(&mut test, text(Message::Strikethrough).as_ref());
    settle(&mut test);
    assert!(
        support::markdown(&test.inner.state).contains("<u>~~beta~~</u>"),
        "{}",
        support::markdown(&test.inner.state)
    );
    assert!(test.inner.state.marked(Mark::Underline));
    assert!(test.inner.state.marked(Mark::Strike));
    assert!(!test.inner.state.marked(Mark::Bold));

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    pick(&mut test, &boxes, 2);
    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Link).as_ref())
    });
    // Hover the block row so the block list stands beside the menu.
    let head = support::point_by_label(&mut test, text(Message::TextBlock).as_ref())
        .expect("the block row");
    test.move_cursor(head);
    settle(&mut test);
    assert!(
        !support::boxes_by_key(&mut test, "block-menu").is_empty(),
        "the block list did not open beside the menu"
    );

    let link_button = support::boxes_by_key(&mut test, "mark-link")
        .into_iter()
        .next()
        .expect("the link button");
    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });

    // The address box hangs under the link mark with its left edge on the button's own edge.
    let prompt = support::boxes_by_key(&mut test, "link-menu")
        .into_iter()
        .next()
        .expect("the link popover");
    let menu = support::boxes_by_key(&mut test, "selection-menu")
        .into_iter()
        .next()
        .expect("the formatting menu");

    assert!(
        (prompt.0 - link_button.0).abs() < 1.0,
        "the link box did not line up with its button: {prompt:?} against {link_button:?}"
    );
    assert!(
        prompt.1 >= link_button.1 + link_button.3
            && prompt.1 <= link_button.1 + link_button.3 + 16.0,
        "the link box did not hang under its mark: {prompt:?} against {link_button:?}"
    );
    assert!(
        prompt.1 < menu.1 + menu.3 && menu.1 + menu.3 - prompt.1 >= 4.0,
        "the link box did not overlap the formatting menu: {prompt:?} against {menu:?}"
    );
    let order: Vec<String> = test
        .inner
        .elements()
        .into_iter()
        .filter_map(|info| info.key)
        .filter(|key| key == "selection-menu" || key == "link-menu" || key == "block-menu")
        .collect();

    assert!(
        order.iter().position(|key| key == "block-menu")
            > order.iter().position(|key| key == "link-menu"),
        "the block list fell under the link box: {order:?}"
    );

    // Cancel closes only the address box; the formatting menu stays.
    test.press_key(Key::Escape);
    settle(&mut test);
    assert!(
        support::boxes_by_key(&mut test, "link-menu").is_empty(),
        "Escape left the link box standing"
    );
    assert!(
        !support::boxes_by_key(&mut test, "selection-menu").is_empty(),
        "Cancel closed the formatting menu too"
    );

    // The menu still opens the prompt for the words it kept.
    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt again", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });
    support::keyboard(&mut test, "the link address");
    test.write_text("https://example.test");
    test.press_key(Key::Enter);
    settle(&mut test);
    assert!(
        support::markdown(&test.inner.state).contains("[gamma](https://example.test)"),
        "{}",
        support::markdown(&test.inner.state)
    );

    // A selection on a link's words says Link is in use.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    pick(&mut test, &boxes, 2);
    assert!(test.inner.state.marked(Mark::Link));

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    // Clear formatting takes the mark off again.
    pick(&mut test, &boxes, 4);
    let italic: rune::Chord = "mod+i".parse().expect("the italic chord");
    support::press_keys(&mut test, italic);
    settle(&mut test);
    assert!(
        support::markdown(&test.inner.state).contains("*echo*"),
        "{}",
        support::markdown(&test.inner.state)
    );

    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::ClearFormatting).as_ref())
    });
    press_label(&mut test, text(Message::ClearFormatting).as_ref());
    settle(&mut test);
    assert!(
        support::markdown(&test.inner.state).ends_with("\n\necho"),
        "{}",
        support::markdown(&test.inner.state)
    );

    // A chord marks a selection in a focused field too.
    let delta = (
        boxes[3][0] as f64 + 4.0,
        (boxes[3][1] + boxes[3][3] / 2.0) as f64,
    );
    test.click_cursor(delta);
    settle(&mut test);
    test.press_key(Key::Home);
    settle(&mut test);

    for _ in 0..5 {
        test.press_shift(Key::Right);
    }

    settle(&mut test);
    let underline: rune::Chord = "mod+u".parse().expect("the underline chord");
    support::press_keys(&mut test, underline);
    settle(&mut test);
    assert!(
        support::markdown(&test.inner.state).contains("<u>delta</u>"),
        "{}",
        support::markdown(&test.inner.state)
    );

    drop(server);
}

#[test]
fn a_whole_read_selection_covers_only_the_words_inside_the_marks() {
    shows(
        "Selecting a whole formatted line picks the words inside its markdown, so every mark reads back and a new one nests inside them.",
    );

    let dir = temp_dir("editor-read-marks");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("***<u>~~test~~</u>***");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 1, "the line did not draw as text: {boxes:?}");

    // Drag from the line's very edge to past its end, so the whole word is taken.
    let start = (
        boxes[0][0] as f64 + 0.1,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    let end = ((boxes[0][0] + boxes[0][2]) as f64 - 8.0, start.1);
    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor(end);
    test.inner.frame(0.0);
    test.release_cursor(end);
    settle(&mut test);

    assert!(test.inner.state.marked(Mark::Bold));
    assert!(test.inner.state.marked(Mark::Italic));
    assert!(test.inner.state.marked(Mark::Underline));
    assert!(test.inner.state.marked(Mark::Strike));
    assert!(!test.inner.state.marked(Mark::Code));

    let code: rune::Chord = "mod+e".parse().expect("the code chord");
    support::press_keys(&mut test, code);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "***<u>~~`test`~~</u>***"
    );

    drop(server);
}

#[test]
fn the_block_list_stands_only_while_its_row_or_it_is_hovered() {
    shows(
        "The block list shows while the pointer rests on its row or on the list, and hides once the pointer leaves both.",
    );

    let dir = temp_dir("editor-block-hover");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 0));

    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::TextBlock).as_ref())
    });

    let head = support::point_by_label(&mut test, text(Message::TextBlock).as_ref())
        .expect("the block row");
    test.move_cursor(head);
    settle(&mut test);
    assert!(
        !support::boxes_by_key(&mut test, "block-menu").is_empty(),
        "the block list did not open on hover"
    );

    // Resting on the list keeps it standing.
    let list = support::boxes_by_key(&mut test, "block-menu")
        .into_iter()
        .next()
        .expect("the block list");
    test.move_cursor((list.0 + list.2 / 2.0, list.1 + list.3 / 2.0));
    settle(&mut test);
    assert!(
        !support::boxes_by_key(&mut test, "block-menu").is_empty(),
        "the block list closed while the pointer was on it"
    );

    // Leaving both hides the list and keeps the formatting menu.
    test.move_cursor((700.0, 600.0));
    for _ in 0..4 {
        settle(&mut test);
    }
    assert!(
        support::boxes_by_key(&mut test, "block-menu").is_empty(),
        "the block list stayed after the pointer left"
    );
    assert!(
        !support::boxes_by_key(&mut test, "selection-menu").is_empty(),
        "hiding the block list closed the formatting menu"
    );

    // Coming back to the row opens it again.
    test.move_cursor(head);
    settle(&mut test);
    assert!(
        !support::boxes_by_key(&mut test, "block-menu").is_empty(),
        "the block list did not open again"
    );

    drop(server);
}

#[test]
fn a_hovered_link_names_its_address_and_edits_it() {
    shows(
        "Resting on a link opens a small card with its address and Copy and Edit. Edit opens the link prompt with the address filled in.",
    );

    let dir = temp_dir("editor-link-hover");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("[site](https://example.test)");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 1, "the line did not draw as text: {boxes:?}");
    let on_link = (
        boxes[0][0] as f64 + 10.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );

    test.move_cursor(on_link);
    let shown = eventually(&mut test, "the link card", |screen| {
        screen.contains("https://example.test")
    });
    assert!(shown.contains(text(Message::CopyLink).as_ref()), "{shown}");
    assert!(shown.contains(text(Message::Edit).as_ref()), "{shown}");

    let card = support::boxes_by_key(&mut test, "link-hover")
        .into_iter()
        .next()
        .expect("the link card");

    assert!(
        card.2 < gaff::theme::DIALOG as f64,
        "the link card took the whole dialog width for a short address: {card:?}"
    );

    // Leaving the link hides the card; coming back brings it again.
    test.move_cursor((700.0, 600.0));
    support::poll_some(&mut test);
    assert!(
        support::boxes_by_key(&mut test, "link-hover").is_empty(),
        "the link card stayed after the pointer left"
    );

    test.move_cursor(on_link);
    eventually(&mut test, "the link card again", |screen| {
        screen.contains("https://example.test")
    });

    // Moving onto the card keeps it up, so Edit can be pressed.
    test.move_cursor((card.0 + card.2 / 2.0, card.1 + card.3 / 2.0));
    settle(&mut test);
    assert!(
        !support::boxes_by_key(&mut test, "link-hover").is_empty(),
        "the link card closed while the pointer was on it"
    );

    press_label(&mut test, text(Message::Edit).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });

    assert_eq!(
        test.inner
            .state
            .linking
            .as_ref()
            .expect("the link prompt")
            .url
            .text,
        "https://example.test"
    );
    assert!(support::boxes_by_key(&mut test, "link-hover").is_empty());

    // The prompt takes the place the link card had.
    let prompt = support::boxes_by_key(&mut test, "link-menu")
        .into_iter()
        .next()
        .expect("the link prompt");

    assert!(
        (prompt.0 - card.0).abs() < 1.0 && (prompt.1 - card.1).abs() < 1.0,
        "the link prompt stood somewhere else: {prompt:?} against {card:?}"
    );

    support::keyboard(&mut test, "the link address");
    let select_all: rune::Chord = "mod+a".parse().expect("the select all chord");
    support::press_keys(&mut test, select_all);
    test.write_text("https://changed.test");
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "[site](https://changed.test)"
    );

    // Delete takes the link off and keeps its words.
    test.move_cursor(on_link);
    eventually(&mut test, "the link card once more", |screen| {
        screen.contains("https://changed.test")
    });
    press_label(&mut test, text(Message::Delete).as_ref());
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "site");

    drop(server);
}

#[test]
fn select_all_takes_the_current_block_then_the_page_and_backspace_clears_it() {
    shows(
        "Cmd+A takes the current block first, the next press takes every block, and Backspace clears the page to one empty block.",
    );

    let dir = temp_dir("editor-select-all-delete");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    let select_all = KeyEvent {
        key: Key::Command('a'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };

    // The first press takes the block the caret stands in, not the whole page.
    test.inner.key(select_all.clone());
    test.inner.frame(0.0);
    settle(&mut test);

    let gamma = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.edit.text == "gamma delta")
        .expect("the caret block");
    let (a, b) = (
        gamma.edit.anchor.min(gamma.edit.focus),
        gamma.edit.anchor.max(gamma.edit.focus),
    );

    assert_eq!(
        (a, b),
        (0, gamma.edit.text.len()),
        "the current block was not taken whole"
    );
    assert_eq!(
        test.inner.selected_text(),
        None,
        "the first press took every block instead of the current one"
    );

    // The second press takes every block on the page.
    test.inner.key(select_all);
    test.inner.frame(0.0);
    settle(&mut test);

    let whole = test.inner.selected_text().expect("every block selected");
    assert_eq!(whole, "Head\n\nalpha beta\n\ngamma delta");

    let menu = eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::MultipleTypes).as_ref())
    });
    assert!(menu.contains(text(Message::Bold).as_ref()), "{menu}");

    // Backspace destroys the selection and leaves one empty text block behind.
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");
    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "the page kept blocks behind"
    );
    assert_eq!(test.inner.state.blocks[0].kind.name(), "text");
    assert_eq!(test.inner.state.blocks[0].edit.text, "");
    assert_eq!(test.inner.selected_text(), None);
    assert!(
        !support::screen(&mut test).contains(text(Message::MultipleTypes).as_ref()),
        "the selection menu stayed after the delete"
    );

    test.write_text("fresh");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "fresh");

    drop(server);
}

#[test]
fn backspace_and_delete_trim_the_edges_of_a_selection_across_blocks() {
    shows(
        "Backspace and Delete remove a selection across blocks: fully covered blocks go, the last block keeps its suffix, and the caret lands at the join.",
    );

    let dir = temp_dir("editor-delete-trim");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("middle one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 3, "the blocks did not draw as text: {boxes:?}");

    let start = (
        boxes[0][0] as f64 + 0.5,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    let end = (
        boxes[2][0] as f64 + 40.0,
        (boxes[2][1] + boxes[2][3] / 2.0) as f64,
    );

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor(end);
    test.inner.frame(0.0);
    test.release_cursor(end);
    settle(&mut test);

    let picked = test
        .inner
        .selected_text()
        .expect("a selection across blocks");
    assert!(
        picked.starts_with("alpha beta\n\nmiddle one\n\n"),
        "{picked:?}"
    );
    assert!(
        picked.len() > "alpha beta\n\nmiddle one\n\n".len(),
        "{picked:?}"
    );

    test.press_key(Key::Delete);
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "a fully covered block stayed behind"
    );
    let left = test.inner.state.blocks[0].edit.text.clone();
    let selected = picked
        .rsplit("\n\n")
        .next()
        .expect("the last block's stretch");
    let expected = "gamma delta"
        .strip_prefix(selected)
        .expect("the selection ends inside the last block");
    assert!(!expected.is_empty(), "{picked:?}");
    assert_eq!(left, expected, "the last block kept the wrong words");
    assert_eq!(
        test.inner.state.focused_block.as_deref(),
        Some(test.inner.state.blocks[0].id.as_str())
    );
    assert_eq!(test.inner.selected_text(), None);

    // A lone Backspace on a whole-block selection also drops that block.
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 0));
    test.press_key(Key::Backspace);
    settle(&mut test);

    test.write_text("first");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("second");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 2, "the new blocks did not draw: {boxes:?}");
    drag_between(&mut test, &boxes, (0, 0));
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "the deleted block stayed behind"
    );
    assert_eq!(test.inner.state.blocks[0].edit.text, "second");

    drop(server);
}

#[test]
fn a_selection_inside_both_end_blocks_joins_what_it_leaves() {
    shows(
        "Backspace or typing over a selection that starts and ends inside blocks keeps one block with the surviving prefix and suffix joined, and leaves the caret at the join.",
    );

    let dir = temp_dir("editor-delete-join");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("middle one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 3, "the blocks did not draw as text: {boxes:?}");

    let start = (
        boxes[0][0] as f64 + 40.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    let end = (
        boxes[2][0] as f64 + 40.0,
        (boxes[2][1] + boxes[2][3] / 2.0) as f64,
    );

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor(end);
    test.inner.frame(0.0);
    test.release_cursor(end);
    settle(&mut test);

    let picked = test
        .inner
        .selected_text()
        .expect("a selection across blocks");
    let parts: Vec<&str> = picked.split("\n\n").collect();
    assert_eq!(parts.len(), 3, "the selection missed a block: {picked:?}");

    let prefix = "alpha beta"
        .strip_suffix(parts[0])
        .expect("the selection starts in the first block");
    let suffix = "gamma delta"
        .strip_prefix(parts[2])
        .expect("the selection ends in the last block");
    assert!(
        !prefix.is_empty() && !suffix.is_empty(),
        "the drag did not leave both ends partial: {picked:?}"
    );

    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "the kept ends stayed apart"
    );
    assert_eq!(
        test.inner.state.blocks[0].edit.text,
        format!("{prefix}{suffix}")
    );
    assert_eq!(
        test.inner.state.focused_block.as_deref(),
        Some(test.inner.state.blocks[0].id.as_str())
    );
    assert_eq!(
        test.inner.state.blocks[0].edit.focus,
        prefix.len(),
        "the caret left the join"
    );

    // Rebuild the three blocks and type over the same mid-block selection.
    let select_all = KeyEvent {
        key: Key::Command('a'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };

    test.inner.key(select_all.clone());
    test.inner.frame(0.0);
    settle(&mut test);
    test.inner.key(select_all);
    test.inner.frame(0.0);
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("middle one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 3, "the new blocks did not draw: {boxes:?}");

    let start = (
        boxes[0][0] as f64 + 40.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    let end = (
        boxes[2][0] as f64 + 40.0,
        (boxes[2][1] + boxes[2][3] / 2.0) as f64,
    );

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor(end);
    test.inner.frame(0.0);
    test.release_cursor(end);
    settle(&mut test);

    let picked = test
        .inner
        .selected_text()
        .expect("a selection across blocks");
    let parts: Vec<&str> = picked.split("\n\n").collect();
    assert_eq!(parts.len(), 3, "the selection missed a block: {picked:?}");

    let prefix = "alpha beta"
        .strip_suffix(parts[0])
        .expect("the selection starts in the first block");
    let suffix = "gamma delta"
        .strip_prefix(parts[2])
        .expect("the selection ends in the last block");
    assert!(
        !prefix.is_empty() && !suffix.is_empty(),
        "the drag did not leave both ends partial: {picked:?}"
    );

    test.write_text("X");
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "typing left the kept ends apart"
    );
    assert_eq!(
        test.inner.state.blocks[0].edit.text,
        format!("{prefix}X{suffix}")
    );
    assert_eq!(
        test.inner.state.blocks[0].edit.focus,
        prefix.len() + 1,
        "the caret did not land after the typed word"
    );

    // Undo puts the three blocks and the mid-block selection back.
    test.inner.key(KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    });
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha beta\n\nmiddle one\n\ngamma delta"
    );
    assert_eq!(
        test.inner.state.chosen.len(),
        3,
        "undo did not put the previous selection back"
    );
    assert!(
        !test.inner.state.restored_marks().is_empty(),
        "the restored selection painted no marks"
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

    // A keyboard mark on the restored selection keeps its marks alive.
    test.inner.key(KeyEvent {
        key: Key::Command('b'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    });
    test.inner.frame(0.0);
    settle(&mut test);
    assert!(
        !test.inner.state.restored_marks().is_empty(),
        "the mark cleared the restored selection's paint"
    );
    test.inner.key(KeyEvent {
        key: Key::Command('b'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    });
    test.inner.frame(0.0);
    settle(&mut test);

    // The restored selection answers Backspace again.
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(test.inner.state.blocks.len(), 1);
    assert_eq!(
        test.inner.state.blocks[0].edit.text,
        format!("{prefix}{suffix}")
    );

    drop(server);
}

#[test]
fn typing_replaces_a_selection_across_blocks_and_cut_copies_then_removes_it() {
    shows(
        "Typing replaces a selection across blocks with the typed words, and cut copies the selected words and removes them.",
    );

    let dir = temp_dir("editor-replace-cut");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    let clipboard = rune::clipboard::memory();

    test.inner.use_clipboard(&clipboard);

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);

    let boxes = read_boxes(&mut test);

    drag_between(&mut test, &boxes, (0, 1));
    let picked = test
        .inner
        .selected_text()
        .expect("a selection across blocks");
    assert_eq!(picked, "alpha\n\nbeta");

    test.write_text("new");
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "new\n\ngamma");
    assert_eq!(test.inner.selected_text(), None);

    // Select the remaining two blocks and cut them.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 1));

    test.inner.key(KeyEvent {
        key: Key::Command('x'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    });
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(
        clipboard.text().as_deref().map(String::as_str),
        Some("new\n\ngamma")
    );
    assert_eq!(support::markdown(&test.inner.state), "");
    assert_eq!(test.inner.state.blocks.len(), 1);

    drop(server);
}

#[test]
fn undo_restores_a_selection_removed_across_blocks() {
    shows(
        "Undo restores a removed selection across blocks as one step, whether it took the page or one block.",
    );

    let dir = temp_dir("editor-undo-blocks");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    let undo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };
    let redo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            shift: true,
            ..Default::default()
        },
    };

    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 2));
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");
    assert_eq!(test.inner.state.blocks.len(), 1);

    // Undo puts every removed block back in one step.
    test.inner.key(undo.clone());
    test.inner.frame(0.0);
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
    test.inner.key(redo);
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");

    test.inner.key(undo.clone());
    test.inner.frame(0.0);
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
    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (1, 1));
    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "alpha\n\ngamma");

    test.inner.key(undo.clone());
    test.inner.frame(0.0);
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
    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "alpha\n\nbeta");

    // It keeps walking back through the blocks that were typed in before that.
    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "alpha");

    test.inner.key(undo);
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "");

    drop(server);
}

#[test]
fn select_all_takes_a_whole_bullet_or_numbered_list_before_the_page() {
    shows(
        "Cmd+A inside a bullet or numbered list takes every item in that list first, and the next press takes every block on the page.",
    );

    let dir = temp_dir("editor-select-list");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("- one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("three");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.press_key(Key::Backspace);
    settle(&mut test);
    test.write_text("1. first");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("second");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "# Head\n\n- one\n- two\n- three\n1. first\n2. second"
    );

    let select_all = KeyEvent {
        key: Key::Command('a'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };

    // Inside the numbered list the first press takes both numbered items, not the page.
    test.inner.key(select_all.clone());
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("first\n\nsecond")
    );
    let menu = eventually(&mut test, "the numbered list menu", |screen| {
        screen.contains(text(Message::NumberedList).as_ref())
            && screen.contains(text(Message::Bold).as_ref())
    });
    assert!(
        menu.contains(text(Message::NumberedList).as_ref()),
        "{menu}"
    );

    test.inner.key(select_all.clone());
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("Head\n\none\n\ntwo\n\nthree\n\nfirst\n\nsecond")
    );

    // Inside the bullet list the first press takes all three bullets.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    let at = (
        boxes[2][0] as f64 + 12.0,
        (boxes[2][1] + boxes[2][3] / 2.0) as f64,
    );
    test.click_cursor(at);
    settle(&mut test);
    test.inner.key(select_all.clone());
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("one\n\ntwo\n\nthree")
    );
    let menu = eventually(&mut test, "the bullet list menu", |screen| {
        screen.contains(text(Message::BulletedList).as_ref())
            && screen.contains(text(Message::Bold).as_ref())
    });
    assert!(
        menu.contains(text(Message::BulletedList).as_ref()),
        "{menu}"
    );

    test.inner.key(select_all);
    test.inner.frame(0.0);
    settle(&mut test);

    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("Head\n\none\n\ntwo\n\nthree\n\nfirst\n\nsecond")
    );

    drop(server);
}

#[test]
fn undo_history_restores_the_selection_the_typing_replaced() {
    shows("When undo walks back into typing, it restores the selection that typing replaced.");

    let dir = temp_dir("editor-undo-history-selection");
    let server = Server::spawn(&dir);

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    let first = (
        boxes[0][0] as f64 + 12.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    test.click_cursor(first);
    settle(&mut test);

    let select_all = KeyEvent {
        key: Key::Command('a'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };
    let undo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };

    // Select the whole first block in its field and type over it.
    test.inner.key(select_all);
    test.inner.frame(0.0);
    settle(&mut test);
    test.write_text("X");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "X\n\ngamma");

    // Remove the second block and undo it.
    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (1, 1));
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "X");

    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "X\n\ngamma");

    // The next undo walks into the typing over the first block's selection.
    test.inner.key(undo);
    test.inner.frame(0.0);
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

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("**beta**");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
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

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    settle(&mut test);

    test.click_cursor((700.0, 600.0));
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

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    let undo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };
    let redo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            shift: true,
            ..Default::default()
        },
    };

    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 2));
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "");

    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );
    assert_eq!(test.inner.state.chosen.len(), 3);

    test.write_text("new");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "new");

    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma",
        "the typed word did not undo as one step"
    );
    assert_eq!(test.inner.state.chosen.len(), 3);

    test.inner.key(redo);
    test.inner.frame(0.0);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "new",
        "redo replayed the older deletion"
    );

    drop(server);
}

#[test]
fn repeated_undo_after_typed_replacement_keeps_going() {
    shows(
        "Undo after a typed replacement keeps walking back through the blocks typed in before the selection.",
    );

    let dir = temp_dir("editor-repeat-undo-replace");
    let server = Server::spawn(&dir);
    sync::runtime().block_on(answers(&dir));
    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);
    let undo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };
    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 2));
    test.press_key(Key::Backspace);
    settle(&mut test);
    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );
    test.write_text("new");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "new");
    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );
    test.inner.key(undo.clone());
    test.inner.frame(0.0);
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

    sync::runtime().block_on(answers(&dir));

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("one two three");
    settle(&mut test);

    let undo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };

    for expected in ["one two ", "one ", ""] {
        test.inner.key(undo.clone());
        test.inner.frame(0.0);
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
    sync::runtime().block_on(answers(&dir));
    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    let undo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            ..Default::default()
        },
    };
    let redo = KeyEvent {
        key: Key::Command('z'),
        mods: Mods {
            cmd: true,
            shift: true,
            ..Default::default()
        },
    };

    test.click_cursor((700.0, 600.0));
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 2));
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "");

    test.inner.key(undo.clone());
    test.inner.frame(0.0);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\ngamma"
    );

    for expected in ["alpha\n\nbeta", "alpha", ""] {
        test.inner.key(undo.clone());
        test.inner.frame(0.0);
        settle(&mut test);
        assert_eq!(support::markdown(&test.inner.state), expected);
    }

    for expected in ["alpha", "alpha\n\nbeta", "alpha\n\nbeta\n\ngamma"] {
        test.inner.key(redo.clone());
        test.inner.frame(0.0);
        settle(&mut test);
        assert_eq!(support::markdown(&test.inner.state), expected);
    }

    drop(server);
}
