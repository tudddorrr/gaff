use crate::support;

use crate::support::{
    Server, begin, click_field, eventually, runner, seed, settle, shows, temp_dir,
};
use gaff::text::{Message, text};
use gaff::theme::{self, space};
use rune::Key;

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
    support::press_first_block(&mut test);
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

    // The menu hangs under the current block, its left edge on the block's own edge.
    let menu = support::boxes_by_key(&mut test, "slash-menu")
        .into_iter()
        .next()
        .expect("the slash menu");
    let block = support::read_boxes(&mut test)
        .into_iter()
        .last()
        .expect("the block's read text");
    let bottom = f64::from(block[1] + block[3]);

    assert!(
        (menu.0 - f64::from(block[0])).abs() < 1.0,
        "the slash menu did not line up with the block: {menu:?} against {block:?}"
    );
    assert!(
        menu.1 >= bottom && menu.1 <= bottom + 16.0,
        "the slash menu did not hang under the block: {menu:?} against {block:?}"
    );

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
fn the_slash_menu_flips_above_a_block_near_the_foot() {
    shows(
        "A slash menu with no room under the block opens above it, still on the block's left edge.",
    );

    let dir = temp_dir("editor-slash-flip");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = support::sized(begin(Some(&base), Some(user.as_str()), &dir), (1280., 480.));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    for n in 1..=11 {
        test.write_text(format!("line {n}"));
        test.press_key(Key::Enter);
        settle(&mut test);
    }

    test.write_text("line 12");
    settle(&mut test);
    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/quote");

    eventually(&mut test, "the menu over the document", |screen| {
        screen.contains(text(Message::QuoteBlock).as_ref())
    });

    let menu = support::boxes_by_key(&mut test, "slash-menu")
        .into_iter()
        .next()
        .expect("the slash menu");
    let block = support::read_boxes(&mut test)
        .into_iter()
        .last()
        .expect("the block's read text");

    assert!(
        (menu.0 - f64::from(block[0])).abs() < 1.0,
        "the flipped menu left the block's edge: {menu:?} against {block:?}"
    );
    assert!(
        menu.1 + menu.3 <= f64::from(block[1]) + 1.0,
        "the menu did not open above the block: {menu:?} against {block:?}"
    );

    drop(server);
}

#[test]
fn the_slash_menu_keeps_the_block_edge_in_lists_and_quotes() {
    shows("The slash menu's left edge sits on the block's outer edge in list and quote blocks.");

    let dir = temp_dir("editor-slash-kinds");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("anchor");
    test.press_key(Key::Enter);
    settle(&mut test);
    test.write_text("item");
    eventually(&mut test, "the second line", |screen| {
        screen.contains("item")
    });

    let left = support::read_boxes(&mut test)
        .into_iter()
        .next()
        .expect("the plain line")[0];

    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/bullet");
    eventually(&mut test, "the bullet in the menu", |screen| {
        screen.contains(text(Message::BulletedList).as_ref())
    });
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "anchor\n\n- item");

    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/");
    settle(&mut test);
    let menu = support::boxes_by_key(&mut test, "slash-menu")
        .into_iter()
        .next()
        .expect("the slash menu in a bullet");
    assert!(
        (menu.0 - f64::from(left)).abs() < 1.0,
        "the menu in a bullet sat inside the block edge: {menu:?} against {left}"
    );
    test.press_key(Key::Escape);
    settle(&mut test);

    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/quote");
    eventually(&mut test, "the quote in the menu", |screen| {
        screen.contains(text(Message::QuoteBlock).as_ref())
    });
    test.press_key(Key::Enter);
    settle(&mut test);

    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/");
    settle(&mut test);
    let menu = support::boxes_by_key(&mut test, "slash-menu")
        .into_iter()
        .next()
        .expect("the slash menu in a quote");
    assert!(
        (menu.0 - f64::from(left)).abs() < 1.0,
        "the menu in a quote sat inside the block edge: {menu:?} against {left}"
    );

    drop(server);
}

#[test]
fn the_slash_menu_follows_the_caret_line_in_a_tall_block() {
    shows(
        "A slash menu in a block taller than the window hangs from the caret's line, not the top bar.",
    );

    let dir = temp_dir("editor-slash-tall");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = support::sized(begin(Some(&base), Some(user.as_str()), &dir), (1280., 480.));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("alpha beta gamma delta epsilon zeta eta ".repeat(30));
    settle(&mut test);
    test.write_text(" /quote");
    settle(&mut test);

    eventually(&mut test, "the menu over the document", |screen| {
        screen.contains(text(Message::QuoteBlock).as_ref())
    });

    let menu = support::boxes_by_key(&mut test, "slash-menu")
        .into_iter()
        .next()
        .expect("the slash menu");
    let caret = support::caret_box(&mut test).expect("the caret in the field");
    let gap = f64::from(caret[1]) - (menu.1 + menu.3);

    assert!(
        gap > -1.0 && gap <= 16.0,
        "the menu did not hang from the caret's line: {menu:?} against {caret:?}"
    );

    drop(server);
}

#[test]
fn a_new_empty_block_shows_the_slash_hint_until_words_land() {
    shows("A new empty block shows Press / to add blocks until words land.");

    let dir = temp_dir("editor-empty-hint");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    eventually(&mut test, "the slash hint on the empty line", |screen| {
        screen.contains("Press / to add blocks")
    });

    test.write_text("words");
    let typed = eventually(&mut test, "the typed word", |screen| {
        screen.contains("words")
    });
    assert!(
        !typed.contains("Press / to add blocks"),
        "the hint stayed under the words: {typed}"
    );

    // A new line starts empty, so the hint comes back on it.
    test.press_key(Key::Enter);
    settle(&mut test);
    eventually(&mut test, "the hint on the new block", |screen| {
        screen.contains("Press / to add blocks")
    });

    // A picked kind keeps its own name for its placeholder.
    test.write_text("/heading 1");
    eventually(&mut test, "the heading in the menu", |screen| {
        screen.contains(text(Message::Heading(1)).as_ref())
    });
    test.press_key(Key::Enter);
    settle(&mut test);
    let heading = eventually(&mut test, "the empty heading's name", |screen| {
        screen.contains(text(Message::Heading(1)).as_ref())
            && !screen.contains("Press / to add blocks")
    });
    assert!(
        !heading.contains("Press / to add blocks"),
        "the empty heading showed the slash hint: {heading}"
    );

    drop(server);
}

#[test]
fn the_slash_menu_shrinks_and_scrolls_instead_of_covering_the_line() {
    shows(
        "A slash menu with no room for its whole list shrinks on the roomier side and scrolls, so it never covers the slash.",
    );

    let dir = temp_dir("editor-slash-fit");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = support::sized(begin(Some(&base), Some(user.as_str()), &dir), (1280., 480.));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("hello");
    settle(&mut test);
    test.press_key(Key::Home);
    settle(&mut test);
    test.write_text("/");
    settle(&mut test);

    eventually(&mut test, "the block list", |screen| {
        screen.contains(text(Message::Divider).as_ref())
    });

    let menu = support::boxes_by_key(&mut test, "slash-menu")
        .into_iter()
        .next()
        .expect("the slash menu");
    let caret = support::caret_box(&mut test).expect("the caret in the line");
    let caret_top = f64::from(caret[1]);
    let caret_bottom = caret_top + f64::from(caret[3]);
    let full = 12.0 * (theme::ROW_HEIGHT + theme::ROW_GAP) + space::SM * 2.0;

    assert!(
        menu.1 >= caret_bottom || menu.1 + menu.3 <= caret_top,
        "the menu covered the slash: {menu:?} against {caret:?}"
    );
    assert!(
        menu.1 + menu.3 <= 480.0,
        "the menu ran past the window's foot: {menu:?}"
    );
    assert!(
        menu.3 < f64::from(full),
        "the menu kept its full height in a short window: {menu:?}"
    );

    // The wheel scrolls the rows inside the menu.
    let first = support::boxes_by_key(&mut test, "pick-text")
        .into_iter()
        .next()
        .expect("the first row");
    support::wheel(
        &mut test,
        (menu.0 + menu.2 / 2.0, menu.1 + menu.3 / 2.0),
        -200.0,
    );
    settle(&mut test);
    let scrolled = support::boxes_by_key(&mut test, "pick-text")
        .into_iter()
        .next()
        .expect("the first row after the wheel");

    assert!(
        scrolled.1 < first.1 - 1.0,
        "the wheel did not scroll the menu: {scrolled:?} against {first:?}"
    );

    // The arrows scroll the pick back into view when it leaves the menu.
    for _ in 0..11 {
        test.press_key(Key::Down);
        settle(&mut test);
    }
    support::poll_some(&mut test);

    let last = support::boxes_by_key(&mut test, "pick-divider")
        .into_iter()
        .next()
        .expect("the divider row");

    assert!(
        last.1 >= menu.1 && last.1 + last.3 <= menu.1 + menu.3 + 1.0,
        "the pick left the menu: {last:?} against {menu:?}"
    );

    drop(server);
}
