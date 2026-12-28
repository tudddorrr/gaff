use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, eventually, press_keys, runner, seed, settle, shows, temp_dir,
};
use rune::Key;

fn editing(name: &str) -> (Server, support::Window, rune::clipboard::MemoryClipboard) {
    let dir = temp_dir(name);
    let server = Server::spawn(&dir);
    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    let clipboard = rune::clipboard::memory();

    test.inner.use_clipboard(&clipboard);
    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    (server, test, clipboard)
}

fn clip(clipboard: &rune::clipboard::MemoryClipboard) -> String {
    clipboard.text().unwrap_or_default().to_string()
}

#[test]
fn copying_across_blocks_pastes_block_and_inline_markdown() {
    shows(
        "Copying blocks pastes markdown: block marks, inline marks, list lines and blank lines between paragraphs.",
    );

    let (server, mut test, clipboard) = editing("copy-markdown");

    test.write_text("# Head");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("**bold** and plain");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("- one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));
    settle(&mut test);

    assert_eq!(
        clip(&clipboard),
        "# Head\n\n**bold** and plain\n\n- one\n- two"
    );

    press_keys(&mut test, "mod+x".parse().expect("the cut chord"));
    settle(&mut test);
    assert_eq!(
        clip(&clipboard),
        "# Head\n\n**bold** and plain\n\n- one\n- two"
    );
    assert_eq!(support::markdown(&test.inner.state), "");

    drop(server);
}

#[test]
fn copying_an_ordered_item_keeps_the_number_the_screen_shows() {
    shows("Copying an ordered item pastes it with the number the document gave it.");

    let (server, mut test, clipboard) = editing("copy-numbered");

    test.write_text("1. one");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("two");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let second = test
        .inner
        .state
        .blocks
        .iter()
        .find(|block| block.kind.name() == "numbered" && block.edit.text == "two")
        .expect("the second numbered item")
        .id
        .clone();
    let len = "two".len();

    test.inner
        .update(|_, tx| tx.select_text(format!("read-{second}"), 0..len));
    test.inner.frame(0.0);
    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));
    settle(&mut test);

    assert_eq!(clip(&clipboard), "2. two");

    drop(server);
}

#[test]
fn copying_inside_a_focused_block_pastes_markdown_and_a_partial_slice() {
    shows(
        "Copying in a block's field pastes the block markdown whole, and the raw slice for part of the block.",
    );

    let (server, mut test, clipboard) = editing("copy-field");
    let id = test
        .inner
        .state
        .blocks
        .first()
        .expect("the first block")
        .id
        .clone();

    test.write_text("# Head");
    settle(&mut test);

    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));
    settle(&mut test);
    assert_eq!(clip(&clipboard), "# Head");

    test.inner
        .update(|_, tx| tx.select_text(format!("read-{id}"), 1..3));
    test.inner.frame(0.0);
    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));
    settle(&mut test);
    assert_eq!(clip(&clipboard), "ea");

    drop(server);
}

#[test]
fn copying_part_of_a_block_keeps_the_marks_inside_the_slice() {
    shows(
        "A partial selection inside one block pastes the raw slice, so marks inside it survive and edge marks drop.",
    );

    let (server, mut test, clipboard) = editing("copy-partial");
    let id = test
        .inner
        .state
        .blocks
        .first()
        .expect("the first block")
        .id
        .clone();

    test.write_text("say **bold** now");
    settle(&mut test);
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    test.inner
        .update(|_, tx| tx.select_text(format!("read-{id}"), 1..10));
    test.inner.frame(0.0);
    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));
    settle(&mut test);

    assert_eq!(clip(&clipboard), "ay **bold** n");

    test.inner
        .update(|_, tx| tx.select_text(format!("read-{id}"), 1..8));
    test.inner.frame(0.0);
    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));
    settle(&mut test);

    assert_eq!(clip(&clipboard), "ay bold");

    drop(server);
}

#[test]
fn copying_the_page_keeps_its_dividers() {
    shows("Copying a document keeps each divider as a markdown rule between the blocks around it.");

    let (server, mut test, clipboard) = editing("copy-divider");

    test.write_text("Above");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("Below");
    settle(&mut test);
    test.press_key(Key::Up);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("---");
    settle(&mut test);
    test.write_text("Middle");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    press_keys(&mut test, "mod+c".parse().expect("the copy chord"));
    settle(&mut test);

    assert_eq!(clip(&clipboard), "Above\n\n---\n\nMiddle\n\nBelow");

    drop(server);
}

#[test]
fn find_prefill_takes_the_visible_words_of_a_selection_not_markdown() {
    shows(
        "Cmd+F over a marked selection fills the find query with the words on screen, not markdown.",
    );

    let (server, mut test, _) = editing("copy-find-prefill");

    test.write_text("**bold** and plain");
    settle(&mut test);
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    press_keys(&mut test, "mod+f".parse().expect("the find chord"));
    settle(&mut test);

    assert_eq!(test.inner.state.find_query.text, "bold and plain");

    drop(server);
}
