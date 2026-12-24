use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, Stub, begin, drag_between, eventually, press_label, published, read_boxes,
    runner, seed, set_up_agent, settle, shows, temp_dir,
};
use gaff::http;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn select_all_takes_the_current_block_then_the_page_and_backspace_clears_it() {
    shows(
        "Cmd+A takes the current block first, the next press takes every block, and Backspace clears the page to one empty block.",
    );

    let dir = temp_dir("editor-select-all-delete");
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
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    // The first press takes the block the caret stands in, not the whole page.
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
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
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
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

    test.click_cursor(EMPTY_ROOM);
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

    test.click_cursor(EMPTY_ROOM);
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
fn deleting_a_selection_spanning_a_blank_block_removes_the_blank_block() {
    shows("A selection across a blank block deletes it with the fully covered blocks around it.");

    let dir = temp_dir("editor-delete-blank");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    assert_eq!(
        test.inner
            .state
            .blocks
            .iter()
            .map(|block| block.edit.text.clone())
            .collect::<Vec<_>>(),
        ["alpha beta", "", "gamma delta"]
    );
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 3, "the blank block did not draw: {boxes:?}");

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
        .expect("a selection across the blank block");
    let (left, right) = picked
        .split_once('\n')
        .expect("newlines between the two blocks");
    let right = right.trim_start_matches('\n');
    let prefix = "alpha beta"
        .strip_suffix(left)
        .expect("the selection starts inside the first block");
    let suffix = "gamma delta"
        .strip_prefix(right)
        .expect("the selection ends inside the last block");

    assert!(
        !prefix.is_empty() && !suffix.is_empty(),
        "the drag did not leave both ends partial: {picked:?}"
    );

    test.press_key(Key::Backspace);
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "the blank block stayed behind"
    );
    assert_eq!(
        test.inner.state.blocks[0].edit.text,
        format!("{prefix}{suffix}")
    );

    drop(server);
}

#[test]
fn a_selection_inside_both_end_blocks_joins_what_it_leaves() {
    shows(
        "Backspace or typing over a selection that starts and ends inside blocks keeps one block with the surviving prefix and suffix joined, and leaves the caret at the join.",
    );

    let dir = temp_dir("editor-delete-join");
    let server = Server::spawn(&dir);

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

    test.click_cursor(EMPTY_ROOM);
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

    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    test.write_text("alpha beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("middle one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma delta");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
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
    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha beta\n\nmiddle one\n\ngamma delta"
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
    support::press_keys(&mut test, "mod+b".parse().expect("the bold chord"));
    settle(&mut test);
    let marked = eventually(&mut test, "the menu over the marked selection", |screen| {
        screen.contains(text(Message::TextBlock).as_ref())
            && screen.contains(text(Message::Bold).as_ref())
    });
    assert!(marked.contains(text(Message::Bold).as_ref()), "{marked}");
    support::press_keys(&mut test, "mod+b".parse().expect("the bold chord"));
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

    test.click_cursor(EMPTY_ROOM);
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
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 1));

    support::press_keys(&mut test, "mod+x".parse().expect("the cut chord"));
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
fn select_all_takes_a_whole_bullet_or_numbered_list_before_the_page() {
    shows(
        "Cmd+A inside a bullet or numbered list takes every item in that list first, and the next press takes every block on the page.",
    );

    let dir = temp_dir("editor-select-list");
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

    // Inside the numbered list the first press takes both numbered items, not the page.
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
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

    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);

    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("Head\n\none\n\ntwo\n\nthree\n\nfirst\n\nsecond")
    );

    // Inside the bullet list the first press takes all three bullets.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    let at = (
        boxes[2][0] as f64 + 12.0,
        (boxes[2][1] + boxes[2][3] / 2.0) as f64,
    );
    test.click_cursor(at);
    settle(&mut test);
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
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

    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);

    assert_eq!(
        test.inner.selected_text().as_deref(),
        Some("Head\n\none\n\ntwo\n\nthree\n\nfirst\n\nsecond")
    );

    drop(server);
}

#[test]
fn an_image_selects_on_a_press_a_drag_and_select_all_then_delete_removes_it() {
    shows("An image block selects on a press, a drag and Cmd+A, and Delete removes it.");

    let dir = temp_dir("editor-image-delete");
    let stub = Stub::spawn(
        "test/stub-model.ts",
        &[(
            "STUB_MARKDOWN",
            "![one](https://example.com/one.png)\n\n![two](https://example.com/two.png)"
                .to_string(),
        )],
    );
    let server = Server::spawn_with(&dir, &[("GAFF_MODEL_API", stub.url.clone())]);

    let (base, user) = published(&dir);
    set_up_agent(&base);
    sync::runtime().block_on(async {
        http::documents::create(&base, "Plan", None)
            .await
            .expect("a new document");
    });

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    eventually(&mut test, "the chat field", |screen| {
        screen.contains(text(Message::AskPlaceholder).as_ref())
    });

    press_label(&mut test, text(Message::AskPlaceholder).as_ref());
    settle(&mut test);
    test.write_text("Put the pictures in the document.");
    test.press_key(Key::Enter);

    eventually(&mut test, "the reply in the chat", |screen| {
        screen.contains("I wrote the block.")
    });
    let images = eventually(&mut test, "the two images in the pane", |screen| {
        screen.contains(text(Message::ImageBlock).as_ref())
            && screen.contains("one")
            && screen.contains("two")
    });
    assert!(images.contains("one") && images.contains("two"), "{images}");
    settle(&mut test);

    // A drag runs from the first image down across the second.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    assert_eq!(
        boxes.len(),
        2,
        "the images did not draw two blocks: {boxes:?}"
    );
    drag_between(&mut test, &boxes, (0, 1));

    let picked = test
        .inner
        .selected_text()
        .expect("a drag across the two images");
    assert!(
        picked.contains("one.png") && picked.contains("two.png"),
        "a drag across the images missed one: {picked:?}"
    );

    // A press on the first image selects it, and Delete removes only it.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let at = support::point(&mut test, "one").expect("the first image's caption");
    test.click_cursor(at);
    settle(&mut test);
    test.press_key(Key::Delete);
    settle(&mut test);

    let left = support::screen(&mut test);
    assert!(
        support::point(&mut test, "one").is_none(),
        "the image the press selected stayed behind:\n{left}"
    );
    assert!(
        support::point(&mut test, "two").is_some(),
        "deleting one image took the other with it:\n{left}"
    );

    // Cmd+A selects the page and Delete clears the last image.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);

    let whole = test
        .inner
        .selected_text()
        .expect("the page selected on the second image");
    assert!(
        whole.contains("https://example.com/two.png"),
        "select all missed the image: {whole:?}"
    );

    test.press_key(Key::Delete);
    settle(&mut test);

    let empty = support::screen(&mut test);
    assert!(
        support::point(&mut test, "two").is_none(),
        "the image select all took stayed behind:\n{empty}"
    );

    drop(stub);
    drop(server);
}
