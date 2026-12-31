use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, eventually, runner, seed, settle, shows, temp_dir,
};
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn tab_nests_list_items_and_backspace_outdents_them() {
    shows("Tab nests a list item, Shift+Tab outdents it, and Enter leaves an empty nested item.");

    let dir = temp_dir("editor-nest");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("- one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    settle(&mut test);
    test.press_key(Key::Tab);
    settle(&mut test);

    assert_eq!(support::markdown(&test.inner.state), "- one\n  - two");

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "- one\n- two");

    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("child");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - child"
    );

    // Enter on an empty nested item outdents one level; typing words keeps it at the top.
    test.press_key(Key::Enter);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("three");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - child\n- three"
    );

    // Backspace at the head of a nested item outdents it before any join.
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("four");
    settle(&mut test);
    test.press_key(Key::Tab);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - child\n- three\n  - four"
    );
    test.press_key(Key::Home);
    settle(&mut test);
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - child\n- three\n- four"
    );

    // A typed task item keeps its task kind on Enter, and a fresh item starts open.
    test.press_key(Key::End);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("- [ ] task");
    settle(&mut test);
    assert_eq!(test.inner.state.blocks.last().unwrap().kind.name(), "task");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("next");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - child\n- three\n- four\n- [ ] task\n- [ ] next"
    );

    drop(server);
}

#[test]
fn a_task_box_toggles_with_a_press_and_lands_in_markdown() {
    shows("A task item's box toggles on a press, and the markdown carries the checked state.");

    let dir = temp_dir("editor-task");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("- [ ] task");
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "- [ ] task");

    let at = {
        test.sync_and_update();

        let checkbox = test
            .inner
            .elements()
            .into_iter()
            .find(|info| info.role == "checkbox")
            .expect("the task checkbox");
        let name = checkbox
            .accessible_name
            .clone()
            .or_else(|| checkbox.label.clone());

        assert_eq!(name.as_deref(), Some("task"), "the checkbox lost its name");
        assert!(
            (checkbox.rect[2] - 16.0).abs() < 0.5,
            "the checkbox measured {} px wide instead of 16",
            checkbox.rect[2]
        );

        let r = checkbox.rect;

        ((r[0] + r[2] / 2.) as f64, (r[1] + r[3] / 2.) as f64)
    };

    test.click_cursor(at);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "- [x] task");

    test.click_cursor(at);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "- [ ] task");

    drop(server);
}

#[test]
fn nested_list_items_step_in_once_and_list_lines_sit_close_together() {
    shows("Nested items step in once and list lines sit close together.");

    let dir = temp_dir("editor-list-layout");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("- one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("nested");
    settle(&mut test);
    test.press_shift(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.press_shift(Key::Tab);
    settle(&mut test);
    test.write_text("two");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - nested\n- two"
    );

    let boxes = support::read_boxes(&mut test);

    assert_eq!(boxes.len(), 3, "the list drew {} lines", boxes.len());

    let step = gaff::theme::INDENT;

    assert!(
        (boxes[1][0] - boxes[0][0] - step).abs() < 1.0,
        "a nested item stepped in by {} px instead of {step}",
        boxes[1][0] - boxes[0][0]
    );
    assert!(
        (boxes[2][0] - boxes[0][0]).abs() < 1.0,
        "the sibling item sat at {} instead of its parent's edge",
        boxes[2][0]
    );

    for pair in boxes.windows(2) {
        let gap = pair[1][1] - (pair[0][1] + pair[0][3]);

        assert!(
            gap <= gaff::theme::space::SM,
            "list lines sat {gap} px apart instead of close together"
        );
    }

    drop(server);
}

fn markers(test: &mut support::Window) -> Vec<(String, f32)> {
    test.sync_and_update();

    test.inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .filter_map(|info| {
            let text = info.text?;
            let mark = text == "•"
                || (text.len() >= 2
                    && text.ends_with('.')
                    && text[..text.len() - 1]
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric()));

            mark.then(|| (text, info.rect[0] + info.rect[2] / 2.0))
        })
        .collect()
}

#[test]
fn every_list_mark_centres_on_one_guide_and_nested_items_step_in() {
    shows("Bullet and number marks share one centre per level, and nested items step in once.");

    let dir = temp_dir("editor-mark-centre");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("- one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("1. first");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("second");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("nested2");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("nested3");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n- two\n1. first\n2. second\n  1. nested2\n  2. nested3"
    );

    let marks = markers(&mut test);
    let bullets: Vec<f32> = marks
        .iter()
        .filter(|(text, _)| text == "•")
        .map(|(_, x)| *x)
        .collect();

    assert_eq!(marks.len(), 6, "the six list marks: {marks:?}");
    assert_eq!(bullets.len(), 2, "the two bullet marks: {marks:?}");

    let top: Vec<f32> = marks
        .iter()
        .map(|(_, x)| *x)
        .filter(|x| *x < bullets[0] + gaff::theme::INDENT / 2.0)
        .collect();
    let nested: Vec<f32> = marks
        .iter()
        .map(|(_, x)| *x)
        .filter(|x| *x >= bullets[0] + gaff::theme::INDENT / 2.0)
        .collect();

    assert_eq!(top.len(), 4, "the four top-level marks: {marks:?}");
    assert_eq!(nested.len(), 2, "the two nested marks: {marks:?}");

    let spread = |xs: &[f32]| {
        xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min)
    };

    assert!(
        spread(&top) <= 1.0,
        "top-level marks sat {} px apart: {marks:?}",
        spread(&top)
    );
    assert!(
        spread(&nested) <= 1.0,
        "nested marks sat {} px apart: {marks:?}",
        spread(&nested)
    );

    let centre = |xs: &[f32]| xs.iter().sum::<f32>() / xs.len() as f32;
    let step = centre(&nested) - centre(&top);

    assert!(
        (step - gaff::theme::INDENT).abs() <= 1.0,
        "nested marks stepped in by {step} px instead of {} px",
        gaff::theme::INDENT
    );

    drop(server);
}

#[test]
fn selected_list_items_shift_and_unshift_together() {
    shows("Dragging across list items selects them, and Tab shifts the selected items together.");

    let dir = temp_dir("editor-list-selection");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("- one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("three");
    settle(&mut test);

    let boxes = support::read_boxes(&mut test);

    support::drag_between(&mut test, &boxes, (1, 2));
    assert_eq!(test.inner.selected_text().as_deref(), Some("two\n\nthree"));

    test.press_key(Key::Tab);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - three"
    );
    assert_eq!(test.inner.state.chosen.len(), 2, "selection kept after Tab");
    assert_eq!(test.inner.selected_text().as_deref(), Some("two\n\nthree"));

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n- two\n- three"
    );
    assert_eq!(
        test.inner.state.chosen.len(),
        2,
        "selection kept after Shift+Tab"
    );
    assert_eq!(test.inner.state.restored_copy(), "- two\n- three");

    let marks: Vec<String> = test
        .inner
        .state
        .restored_marks()
        .iter()
        .map(|mark| mark.path().to_string())
        .collect();

    assert_eq!(marks.len(), 2, "the selection painted two lines");
    test.sync_and_update();
    let paths: Vec<String> = test
        .inner
        .elements()
        .into_iter()
        .map(|info| info.path)
        .collect();

    for mark in marks {
        assert!(
            paths.contains(&mark),
            "the restored mark path is missing: {mark}"
        );
    }

    // The restored selection still answers Tab, and a press elsewhere clears it.
    test.press_key(Key::Tab);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - three"
    );

    test.press_shift(Key::Tab);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n- two\n- three"
    );
    assert_eq!(test.inner.state.chosen.len(), 2);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    assert!(
        test.inner.state.chosen.is_empty(),
        "a press elsewhere did not clear the restored selection"
    );

    drop(server);
}

#[test]
fn ordered_list_marks_cycle_numbers_letters_and_romans_by_depth() {
    shows("Ordered lists step from numbers to letters to roman numerals, then back to numbers.");

    let dir = temp_dir("editor-list-cycle");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("1. one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("three");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("child");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("next");
    test.press_key(Key::Tab);
    settle(&mut test);

    let texts: Vec<String> = markers(&mut test)
        .into_iter()
        .map(|(text, _)| text)
        .collect();

    assert_eq!(texts, ["1.", "a.", "b.", "i.", "1."]);

    drop(server);
}

#[test]
fn an_empty_numbered_item_keeps_its_number_and_the_count() {
    shows("An empty numbered item shows its mark, and the items under it keep counting.");

    let dir = temp_dir("editor-number-blank");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("1. ");
    settle(&mut test);

    assert!(support::screen(&mut test).contains(text(Message::NumberedList).as_ref()));
    assert_eq!(
        markers(&mut test)
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        ["1."]
    );

    test.write_text("one");
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(
        markers(&mut test)
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        ["1.", "2."]
    );

    test.write_text("two");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("three");
    settle(&mut test);

    assert_eq!(
        markers(&mut test)
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        ["1.", "2.", "3."]
    );

    // Emptying the middle item leaves its number in place and the third item at 3.
    test.press_key(Key::Up);
    settle(&mut test);
    for _ in 0..3 {
        test.press_key(Key::Backspace);
    }
    settle(&mut test);
    assert!(test.inner.state.blocks[1].edit.text.is_empty());
    assert_eq!(
        markers(&mut test)
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        ["1.", "2.", "3."]
    );

    drop(server);
}

#[test]
fn selected_nested_items_outdent_with_shift_tab_and_keep_the_selection() {
    shows("Selecting nested list items and pressing Shift+Tab outdents them together.");

    let dir = temp_dir("editor-list-outdent-selection");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("- one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("three");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n  - two\n  - three"
    );

    let boxes = support::read_boxes(&mut test);

    support::drag_between(&mut test, &boxes, (1, 2));
    test.press_shift(Key::Tab);
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "- one\n- two\n- three"
    );
    assert_eq!(
        test.inner.state.chosen.len(),
        2,
        "selection kept after Shift+Tab"
    );
    assert_eq!(test.inner.state.restored_copy(), "- two\n- three");
    assert_eq!(
        test.inner.state.restored_marks().len(),
        2,
        "the selection painted two lines"
    );

    drop(server);
}

#[test]
fn outdenting_selected_deep_items_keeps_their_selection_inside_the_parent_list() {
    shows(
        "Shift+Tab on selected deep items outdents them into the parent list and keeps them selected.",
    );

    let dir = temp_dir("editor-list-outdent-deep");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("- root");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("parent");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("one");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "- root\n  - parent\n    - one\n    - two"
    );

    let boxes = support::read_boxes(&mut test);

    support::drag_between(&mut test, &boxes, (2, 3));
    test.press_shift(Key::Tab);
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "- root\n  - parent\n  - one\n  - two"
    );
    assert_eq!(
        test.inner.state.chosen.len(),
        2,
        "selection kept after Shift+Tab"
    );
    assert_eq!(test.inner.state.restored_copy(), "  - one\n  - two");

    let marks: Vec<String> = test
        .inner
        .state
        .restored_marks()
        .iter()
        .map(|mark| mark.path().to_string())
        .collect();

    assert_eq!(marks.len(), 2, "the selection painted two lines");
    test.sync_and_update();
    let paths: Vec<String> = test
        .inner
        .elements()
        .into_iter()
        .map(|info| info.path)
        .collect();

    for mark in marks {
        assert!(
            paths.contains(&mark),
            "the restored mark path is missing: {mark}"
        );
    }

    drop(server);
}
