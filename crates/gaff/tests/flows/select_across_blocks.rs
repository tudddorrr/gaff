use crate::support;

use std::path::Path;

use crate::support::{
    Server, answers, begin, eventually, press_label, runner, settle, shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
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
