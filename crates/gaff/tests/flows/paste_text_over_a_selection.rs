use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, eventually, read_boxes, runner, seed, settle, shows, temp_dir,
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
fn a_pasted_line_over_a_selection_across_blocks_replaces_it_like_typing() {
    shows(
        "Pasting words over a selection that spans blocks replaces the selection the way a typed character does, and one undo puts the blocks and the selection back.",
    );

    let (server, mut test) = editing("paste-cross-block");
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
    let tail = "gamma delta"
        .strip_prefix(
            picked
                .rsplit("\n\n")
                .next()
                .expect("the last block's stretch"),
        )
        .expect("the selection ends inside the last block");

    test.inner.paste("replaced");
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "a fully covered block stayed behind the paste"
    );
    assert_eq!(
        test.inner.state.blocks[0].edit.text,
        format!("replaced{tail}"),
        "the paste did not land at the join"
    );

    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "alpha beta\n\nmiddle one\n\ngamma delta",
        "one undo did not put the blocks back"
    );
    assert!(
        !test.inner.state.restored_marks().is_empty() || test.inner.selected_text().is_some(),
        "undo did not put the selection back"
    );

    drop(server);
}

#[test]
fn pasted_lines_become_one_block_each() {
    shows(
        "Pasting several lines splits them into one block per line, and the words before and after the selection stay as text blocks around them.",
    );

    let (server, mut test) = editing("paste-lines");
    test.write_text("gamma delta");
    settle(&mut test);

    test.press_key(Key::Home);
    for _ in 0..5 {
        test.press_shift(Key::Right);
    }
    settle(&mut test);

    test.inner.paste("one\ntwo");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "one\n\ntwo\n\ndelta",
        "the pasted lines did not become one block each"
    );

    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "gamma delta",
        "one undo did not put the words back"
    );

    drop(server);
}

#[test]
fn a_pasted_markdown_paste_becomes_the_blocks_it_names() {
    shows(
        "Pasting markdown makes a heading, list items, a quote, a divider, a code block, a marked line and a table.",
    );

    let (server, mut test) = editing("paste-markdown");

    test.inner.paste(
        "# Head\n\n- one\n- two\n\n> quoted\n\n---\n\n```rust main.rs\nfn main() {}\n```\n\n**bold** words\n\n| A | B |\n| :--- | ---: |\n| 1 | 2 |",
    );
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "# Head\n\n- one\n- two\n\n> quoted\n\n---\n\n```rust main.rs\nfn main() {}\n```\n\n**bold** words\n\n| A | B |\n| --- | ---: |\n| 1 | 2 |",
        "the pasted markdown did not become the blocks it names"
    );

    let kinds: Vec<String> = test
        .inner
        .state
        .blocks
        .iter()
        .map(|block| block.kind.name().to_string())
        .collect();

    assert_eq!(
        kinds,
        [
            "heading1", "bullet", "bullet", "quote", "divider", "code", "text", "table"
        ],
        "the pasted blocks took the wrong kinds"
    );

    let code = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.kind.name() == "code")
        .expect("the pasted code block");

    assert_eq!(code.code_language.as_deref(), Some("rust"));
    assert_eq!(code.title.as_deref(), Some("main.rs"));

    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "",
        "one undo did not take the pasted blocks off"
    );

    drop(server);
}

#[test]
fn a_markdown_paste_inside_a_code_block_stays_literal() {
    shows("Pasting markdown into a code block keeps the clipboard's own words and lines.");

    let (server, mut test) = editing("paste-code-literal");
    test.write_text("/code");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);

    test.inner.paste("# Head\n- one");
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks.len(),
        1,
        "the markdown paste split the code block"
    );
    assert_eq!(test.inner.state.blocks[0].kind.name(), "code");
    assert_eq!(
        test.inner.state.blocks[0].edit.text, "# Head\n- one",
        "the code block did not keep the pasted words"
    );

    drop(server);
}

#[test]
fn pasting_at_the_caret_with_no_selection_splits_lines_into_blocks() {
    shows("Pasting several lines at the caret with no words selected makes a block per line.");

    let (server, mut test) = editing("paste-caret");
    test.write_text("before");
    settle(&mut test);

    test.inner.paste("\n- one\n- two");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "before\n\n- one\n- two",
        "the lines pasted at the caret did not become blocks"
    );

    drop(server);
}

#[test]
fn pasted_lines_over_a_selection_across_blocks_land_where_the_selection_was() {
    shows(
        "Pasting several lines over a selection that spans blocks drops the covered blocks and puts one block per line where the selection started.",
    );

    let (server, mut test) = editing("paste-lines-cross-block");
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
    let tail = "gamma delta"
        .strip_prefix(
            picked
                .rsplit("\n\n")
                .next()
                .expect("the last block's stretch"),
        )
        .expect("the selection ends inside the last block");

    test.inner.paste("one\ntwo");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        format!("one\n\ntwo\n\n{tail}"),
        "the pasted lines did not land at the join"
    );

    drop(server);
}

#[test]
fn pasted_lines_over_a_table_land_under_it_and_stay_out_of_its_markdown() {
    shows(
        "Pasting several lines over a selection that starts inside a table keeps the pasted words out of the table's markdown and puts the lines under it as blocks.",
    );

    let (server, mut test) = editing("paste-lines-table");
    test.inner
        .paste("| Area | State |\n| --- | --- |\n| Blocks | Shipped |");
    settle(&mut test);
    test.press_key(Key::Down);
    settle(&mut test);
    test.press_key(Key::Down);
    settle(&mut test);
    test.write_text("below");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(
        boxes.len(),
        5,
        "the table cells and the line under them did not draw: {boxes:?}"
    );

    let start = (
        boxes[0][0] as f64 + 12.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    let end = (
        boxes[4][0] as f64 + 40.0,
        (boxes[4][1] + boxes[4][3] / 2.0) as f64,
    );

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor(end);
    test.inner.frame(0.0);
    test.release_cursor(end);
    settle(&mut test);

    test.inner.paste("one\ntwo");
    settle(&mut test);

    let kinds: Vec<String> = test
        .inner
        .state
        .blocks
        .iter()
        .map(|block| block.kind.name().to_string())
        .collect();

    assert_eq!(
        kinds,
        ["table", "text", "text"],
        "the pasted lines did not land under the table as blocks"
    );

    let table = &test.inner.state.blocks[0].edit.text;

    assert!(
        !table.contains("one") && !table.contains("two"),
        "the pasted lines landed inside the table's markdown: {table:?}"
    );
    assert_eq!(test.inner.state.blocks[1].edit.text, "one");
    assert_eq!(test.inner.state.blocks[2].edit.text, "two");

    drop(server);
}

#[test]
fn a_block_paste_inside_a_list_item_keeps_both_halves_in_the_list() {
    shows(
        "Pasting a list item inside a bullet splits it into bullets, so the words left on either side keep their mark.",
    );

    let (server, mut test) = editing("paste-list-split");
    test.write_text("- hello world");
    settle(&mut test);

    test.press_key(Key::Home);
    for _ in 0..6 {
        test.press_key(Key::Right);
    }
    settle(&mut test);

    test.inner.paste("- item");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "- hello\n- item\n- world",
        "the split list item lost its mark on one side"
    );

    drop(server);
}
