use crate::support;

use crate::support::{
    Server, begin, eventually, eventually_labels, point_by_label, press_label, runner, seed,
    settle, shows, temp_dir,
};
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn a_divider_between_blocks_starts_a_new_line_under_it() {
    shows(
        "Typing three dashes between two paragraphs opens a new line under the divider, so the words typed next stay there.",
    );

    let dir = temp_dir("divider-middle");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("Above");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Below");
    settle(&mut test);

    // Up takes the caret to the end of the paragraph above, and Enter opens an empty line between.
    test.press_key(Key::Up);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("---");

    eventually_labels(&mut test, "the divider between the paragraphs", |labels| {
        labels.contains(text(Message::Divider).as_ref())
    });
    settle(&mut test);

    test.write_text("Middle");
    settle(&mut test);
    eventually(
        &mut test,
        "the line between the divider and Below",
        |screen| screen.contains("Middle"),
    );
    assert_eq!(
        support::markdown(&test.inner.state),
        "Above\n\n---\n\nMiddle\n\nBelow"
    );

    drop(server);
}

#[test]
fn the_slash_menu_makes_a_divider_and_the_arrows_skip_it() {
    shows(
        "The slash menu turns a line into a divider, and the arrow keys skip over the rule to the lines beside it.",
    );

    let dir = temp_dir("divider-slash");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("Above");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("/divider");

    eventually(&mut test, "the divider in the slash menu", |screen| {
        screen.contains(text(Message::Divider).as_ref())
    });
    test.press_key(Key::Enter);
    settle(&mut test);
    eventually_labels(&mut test, "the divider", |labels| {
        labels.contains(text(Message::Divider).as_ref())
    });
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "Above\n\n---");

    test.write_text("Below");
    settle(&mut test);
    eventually(&mut test, "the line under the divider", |screen| {
        screen.contains("Below")
    });

    test.press_key(Key::Up);
    settle(&mut test);
    test.write_text("!");
    settle(&mut test);
    eventually(&mut test, "the words edited above the divider", |screen| {
        screen.contains("Above!")
    });

    test.press_key(Key::Down);
    settle(&mut test);
    test.write_text("?");
    settle(&mut test);
    eventually(&mut test, "the words edited below the divider", |screen| {
        screen.contains("Below?")
    });
    assert_eq!(
        support::markdown(&test.inner.state),
        "Above!\n\n---\n\nBelow?"
    );

    drop(server);
}

#[test]
fn the_block_menu_turns_a_line_into_a_divider() {
    shows(
        "Picking Divider from the block menu drops the line's words and opens a text line under the rule.",
    );

    let dir = temp_dir("divider-menu");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("Words");
    settle(&mut test);
    test.press_key(Key::Home);
    settle(&mut test);

    for _ in 0..5 {
        test.press_shift(Key::Right);
    }

    settle(&mut test);
    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::TextBlock).as_ref())
    });

    let head = point_by_label(&mut test, text(Message::TextBlock).as_ref()).expect("the block row");
    test.move_cursor(head);
    settle(&mut test);
    assert!(
        !support::boxes_by_key(&mut test, "block-menu").is_empty(),
        "the block list did not open beside the menu"
    );

    press_label(&mut test, text(Message::Divider).as_ref());
    settle(&mut test);
    eventually_labels(&mut test, "the divider", |labels| {
        labels.contains(text(Message::Divider).as_ref())
    });
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "---");

    test.write_text("Next");
    settle(&mut test);
    eventually(&mut test, "the line under the divider", |screen| {
        screen.contains("Next")
    });
    assert_eq!(support::markdown(&test.inner.state), "---\n\nNext");

    drop(server);
}

#[test]
fn a_document_that_opens_on_a_divider_leaves_the_caret_nowhere_until_a_press() {
    shows(
        "A document whose first block is a divider opens with no caret until a press places one under the rule.",
    );

    let dir = temp_dir("divider-open");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let start = begin(Some(&base), Some(user.as_str()), &dir);
    let mut test = runner(start.clone());

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("---");

    eventually_labels(&mut test, "the divider first on the page", |labels| {
        labels.contains(text(Message::Divider).as_ref())
    });
    settle(&mut test);
    test.write_text("Below");
    settle(&mut test);
    eventually(&mut test, "the line under the divider", |screen| {
        screen.contains("Below")
    });
    assert_eq!(support::markdown(&test.inner.state), "---\n\nBelow");

    drop(test);

    let mut again = runner(start);

    eventually(
        &mut again,
        "the line under the divider after a reopen",
        |screen| screen.contains("Below"),
    );
    settle(&mut again);
    let below = support::block_text_box(&mut again, "Below").expect("the line under the divider");
    again.click_cursor((
        (below[0] + below[2] - 2.0) as f64,
        (below[1] + below[3] / 2.0) as f64,
    ));
    settle(&mut again);
    again.press_key(Key::End);
    settle(&mut again);
    again.write_text("!");
    settle(&mut again);
    eventually(&mut again, "the words typed under the divider", |screen| {
        screen.contains("Below!")
    });
    assert_eq!(support::markdown(&again.inner.state), "---\n\nBelow!");

    drop(server);
}
