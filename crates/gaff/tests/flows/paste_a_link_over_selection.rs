use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, drag_between, eventually, read_boxes, runner, seed, settle, shows,
    temp_dir,
};
use rune::Key;

fn editing(name: &str) -> (Server, support::Window) {
    let dir = temp_dir(name);
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    (server, test)
}

#[test]
fn a_pasted_link_wraps_the_selected_words_and_undoes_in_one_step() {
    shows(
        "Pasting a link over selected words makes them a link, keeps the selection on the label, and one undo takes it off.",
    );

    let (server, mut test) = editing("paste-link-block");
    test.write_text("gamma delta");
    settle(&mut test);

    test.press_key(Key::Home);
    for _ in 0..5 {
        test.press_shift(Key::Right);
    }
    settle(&mut test);

    test.inner.paste("https://example.test/doc");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "[gamma](https://example.test/doc) delta",
        "the pasted link did not wrap the selected words"
    );
    let block = &test.inner.state.blocks[0];
    assert_eq!(
        (
            block.edit.anchor.min(block.edit.focus),
            block.edit.anchor.max(block.edit.focus)
        ),
        (1, 6),
        "the label lost its selection after the paste"
    );

    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "gamma delta",
        "one undo did not take the link off"
    );

    drop(server);
}

#[test]
fn a_pasted_link_with_no_selection_or_prose_keeps_the_normal_paste() {
    shows(
        "With no words selected an address pastes as plain text, and text that is not one address replaces the selection.",
    );

    let (server, mut test) = editing("paste-link-plain");
    test.write_text("plain");
    test.press_key(Key::Home);
    for _ in 0..5 {
        test.press_shift(Key::Right);
    }
    settle(&mut test);

    test.inner.paste("words");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "words",
        "plain pasted words did not replace the selection"
    );

    test.press_key(Key::End);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.inner.paste("https://example.test/plain");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "words\n\nhttps://example.test/plain",
        "a link with no selection did not paste as plain text"
    );

    drop(server);
}

#[test]
fn a_pasted_address_with_parentheses_encodes_them_in_the_link() {
    shows(
        "An address with parentheses becomes a link whose address keeps them percent-encoded, so the link is not truncated.",
    );

    let (server, mut test) = editing("paste-link-parens");
    test.write_text("Rust");
    test.press_key(Key::Home);
    for _ in 0..4 {
        test.press_shift(Key::Right);
    }
    settle(&mut test);

    test.inner
        .paste("https://en.wikipedia.org/wiki/Rust_(programming_language)");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "[Rust](https://en.wikipedia.org/wiki/Rust_%28programming_language%29)",
        "the parenthesized address was not percent-encoded"
    );

    drop(server);
}

#[test]
fn pasting_over_a_link_swaps_its_address_and_two_links_keep_their_words() {
    shows(
        "Pasting over a link keeps the label and swaps the address, whether the words or the whole link is selected, and two links in one selection keep their words.",
    );

    let (server, mut test) = editing("paste-link-swap");
    test.write_text("[site](https://old.example.test)");
    settle(&mut test);

    test.press_key(Key::Home);
    for _ in 0..4 {
        test.press_shift(Key::Right);
    }
    settle(&mut test);
    test.inner.paste("https://new.example.test");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "[site](https://new.example.test)",
        "pasting over a link's words did not keep its label and swap the address"
    );

    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    test.inner.paste("https://whole.example.test");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "[site](https://whole.example.test)",
        "selecting the whole link did not swap its address"
    );

    test.press_key(Key::End);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("[a](https://x.test) and [b](https://y.test)");
    settle(&mut test);
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    test.inner.paste("https://z.test");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "[site](https://whole.example.test)\n\n[[a](https://x.test) and [b](https://y.test)](https://z.test)",
        "a selection holding two links lost words"
    );

    drop(server);
}

#[test]
fn a_pasted_link_wraps_each_block_of_a_selection_and_skips_code() {
    shows(
        "Pasting a link over a selection across blocks links the words in every text block and leaves code blocks alone.",
    );

    let (server, mut test) = editing("paste-link-blocks");
    test.write_text("alpha");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("beta");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("/code");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("gamma");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 3, "the blocks did not draw as text: {boxes:?}");
    drag_between(&mut test, &boxes, (0, 2));

    test.inner.paste("https://example.test/all");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "[alpha](https://example.test/all)\n\n[beta](https://example.test/all)\n\n```\ngamma\n```",
        "the cross-block paste did not wrap each text block or skipped code"
    );

    for label in ["alpha", "beta"] {
        let block = test
            .inner
            .state
            .blocks
            .iter()
            .find(|block| block.edit.text.starts_with(&format!("[{label}](")))
            .unwrap_or_else(|| panic!("no wrapped block for {label}"));
        let piece = test
            .inner
            .state
            .chosen
            .iter()
            .find(|piece| piece.block == block.id)
            .unwrap_or_else(|| panic!("the wrapped words left the selection: {label}"));

        assert_eq!(
            (piece.from, piece.to),
            (1, 1 + label.len()),
            "the selection did not stay on the link label for {label}"
        );
    }

    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha\n\nbeta\n\n```\ngamma\n```",
        "one undo did not take the cross-block links off"
    );

    drop(server);
}

#[test]
fn a_pasted_link_wraps_the_selected_words_in_a_table_cell() {
    shows("Pasting a link over selected words in a table cell wraps them inside the cell.");

    let (server, mut test) = editing("paste-link-cell");
    test.write_text("/table");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Site");
    test.press_key(Key::Home);
    for _ in 0..4 {
        test.press_shift(Key::Right);
    }
    settle(&mut test);

    test.inner.paste("https://example.test/site");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "| [Site](https://example.test/site) |  |\n| --- | --- |\n|  |  |",
        "the table cell paste did not wrap the cell's words"
    );

    drop(server);
}
