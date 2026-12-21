use crate::support;

use std::path::Path;

use crate::support::{
    Server, answers, begin, eventually, press_label, runner, settle, shows, temp_dir,
};
use gaff::discovery;
use gaff::http;
use gaff::ids::UserId;
use gaff::screen::Mark;
use gaff::sync;
use gaff::text::{Message, text};
use rune::Key;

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
