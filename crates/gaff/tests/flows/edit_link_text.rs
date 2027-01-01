use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, drag_between, eventually, press_label, read_boxes, runner, seed,
    settle, shows, temp_dir,
};
use gaff::text::{Message, text};
use rune::Key;

#[test]
fn a_link_takes_new_words_from_the_prompt() {
    shows(
        "The link prompt opens on the link's words in a Text field. New words there change the link's words and keep its address, and an empty Text field keeps the words it had.",
    );

    let dir = temp_dir("editor-link-words");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 0));
    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Link).as_ref())
    });

    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });

    assert_eq!(
        support::field_text(&mut test, text(Message::LinkText).as_ref()).as_deref(),
        Some("gamma"),
        "the link prompt did not open on the selected words"
    );

    support::keyboard_on(&mut test, "link-url", "the link address");
    test.write_text("https://example.test");

    // Tab moves the keyboard from the address to the words.
    test.press_key(Key::Tab);
    support::keyboard_on(&mut test, "link-text", "the link words");
    let select_all: rune::Chord = "mod+a".parse().expect("the select all chord");
    support::press_keys(&mut test, select_all);
    test.write_text("docs");
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "[docs](https://example.test)",
        "the prompt did not write the typed words"
    );

    // Editing from the card opens on the link's words and keeps the address.
    let boxes = read_boxes(&mut test);
    let on_link = (
        boxes[0][0] as f64 + 10.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    test.move_cursor(on_link);
    eventually(&mut test, "the link card", |screen| {
        screen.contains("https://example.test")
    });
    let card = support::boxes_by_key(&mut test, "link-hover")
        .into_iter()
        .next()
        .expect("the link card");
    test.move_cursor((card.0 + card.2 / 2.0, card.1 + card.3 / 2.0));
    settle(&mut test);
    press_label(&mut test, text(Message::Edit).as_ref());
    eventually(&mut test, "the link prompt again", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });

    assert_eq!(
        support::field_text(&mut test, text(Message::LinkText).as_ref()).as_deref(),
        Some("docs"),
        "the prompt did not open on the link's words"
    );

    test.press_key(Key::Tab);
    support::keyboard_on(&mut test, "link-text", "the link words");
    support::press_keys(&mut test, select_all);
    test.write_text("site");
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "[site](https://example.test)",
        "new words did not keep the link's address"
    );

    // An empty Text field keeps the words the link already had.
    test.move_cursor(on_link);
    eventually(&mut test, "the link card once more", |screen| {
        screen.contains("https://example.test")
    });
    test.move_cursor((card.0 + card.2 / 2.0, card.1 + card.3 / 2.0));
    settle(&mut test);
    press_label(&mut test, text(Message::Edit).as_ref());
    eventually(&mut test, "the link prompt once more", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });
    test.press_key(Key::Tab);
    support::keyboard_on(&mut test, "link-text", "the link words");
    support::press_keys(&mut test, select_all);
    test.press_key(Key::Backspace);
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "[site](https://example.test)",
        "an empty Text field changed the link's words"
    );

    drop(server);
}

#[test]
fn a_selection_of_two_links_takes_one_text_for_both() {
    shows("A selection that touches two links changes both links' words to the one text typed.");

    let dir = temp_dir("editor-link-words-many");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("[first](https://x.test)");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("[second](https://y.test)");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(
        boxes.len(),
        2,
        "the links did not draw as two lines: {boxes:?}"
    );

    // The drag starts on the first link's first word and ends past the second link's last word,
    // so each piece of the selection is one link's words.
    let start = (
        boxes[0][0] as f64 + 0.5,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    let end = (
        (boxes[1][0] + boxes[1][2]) as f64 + 4.0,
        (boxes[1][1] + boxes[1][3] / 2.0) as f64,
    );
    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor(end);
    test.inner.frame(0.0);
    test.release_cursor(end);
    settle(&mut test);

    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Link).as_ref())
    });
    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });

    assert_eq!(
        support::field_text(&mut test, text(Message::LinkText).as_ref()).as_deref(),
        Some(""),
        "the prompt opened with words that would reach both links"
    );

    test.press_key(Key::Tab);
    support::keyboard_on(&mut test, "link-text", "the link words");
    let select_all: rune::Chord = "mod+a".parse().expect("the select all chord");
    support::press_keys(&mut test, select_all);
    test.write_text("both");
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "[both](https://x.test)\n\n[both](https://x.test)",
        "one text did not reach both links"
    );

    drop(server);
}

#[test]
fn a_selection_of_plain_words_across_blocks_drops_the_text_field() {
    shows(
        "A selection of plain words across blocks keeps each block's own words, so it has no Text field.",
    );

    let dir = temp_dir("editor-link-words-blocks");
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
    assert_eq!(
        boxes.len(),
        2,
        "the words did not draw as two lines: {boxes:?}"
    );
    drag_between(&mut test, &boxes, (0, 1));

    eventually(&mut test, "the menu over the selection", |screen| {
        screen.contains(text(Message::Link).as_ref())
    });
    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });

    assert_eq!(
        support::field_text(&mut test, text(Message::LinkText).as_ref()),
        None,
        "the prompt offered one text for two blocks of plain words"
    );

    support::keyboard_on(&mut test, "link-url", "the link address");
    test.write_text("https://example.test");
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "[alpha](https://example.test)\n\n[beta](https://example.test)",
        "the prompt did not keep each block's own words"
    );

    drop(server);
}
