use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, drag_between, eventually, opened_links, press_label, read_boxes,
    runner, seed, settle, shows, temp_dir,
};
use gaff::screen::Mark;
use gaff::text::{Message, text};
use rune::{Key, Mods, PhysicalInput};

#[test]
fn a_selection_opens_the_menu_that_marks_and_shapes_it() {
    shows("A selection opens a menu, and a mark wraps the selected words.");

    let dir = temp_dir("editor-menu");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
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
fn the_formatting_marks_shape_the_selection() {
    shows(
        "Bold, italic, underline and strikethrough shape the selected words from the menu or their chords, and clear formatting takes them off.",
    );

    let dir = temp_dir("editor-marks");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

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
    test.click_cursor(EMPTY_ROOM);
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
        support::label_box(test, text(Message::TextBlock).as_ref()).expect("the menu head")[0]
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

    test.click_cursor(EMPTY_ROOM);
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

    let caps = bold.keycaps_on(rune::KeyPlatform::current());
    let expected = format!("{} {}", text(Message::Bold), caps.join(" "));
    let tip = support::tooltip(&mut test, "the bold mark's tooltip");
    assert_eq!(tip, expected, "the tooltip lost its chord: {tip:?}");
    test.move_cursor(EMPTY_ROOM);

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

    test.click_cursor(EMPTY_ROOM);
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

    drop(server);
}

#[test]
fn the_link_mark_hangs_its_prompt_under_the_selection_and_cancels_alone() {
    shows(
        "The link mark hangs its address prompt under the selection start. Escape closes only the prompt, and Apply keeps the link.",
    );

    let dir = temp_dir("editor-link-mark");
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
    assert_eq!(boxes.len(), 1, "the block did not draw as text: {boxes:?}");

    drag_between(&mut test, &boxes, (0, 0));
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

    let start = boxes[0];
    let start_bottom = f64::from(start[1] + start[3]);
    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });
    // Both menus hang under the selection start, their left edge on the first selected word.
    let prompt = support::boxes_by_key(&mut test, "link-menu")
        .into_iter()
        .next()
        .expect("the link popover");
    let menu = support::boxes_by_key(&mut test, "selection-menu")
        .into_iter()
        .next()
        .expect("the formatting menu");

    assert!(
        (menu.0 - f64::from(start[0])).abs() < 1.0,
        "the formatting menu did not line up with the selection start: {menu:?} against {start:?}"
    );
    assert!(
        menu.1 >= start_bottom && menu.1 <= start_bottom + 16.0,
        "the formatting menu did not hang under the selection: {menu:?} against {start:?}"
    );
    assert!(
        (prompt.0 - f64::from(start[0])).abs() < 1.0,
        "the link box did not line up with the link start: {prompt:?} against {start:?}"
    );
    assert!(
        prompt.1 >= start_bottom && prompt.1 <= start_bottom + 16.0,
        "the link box did not hang under the selection start: {prompt:?} against {start:?}"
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
        support::label_box(&mut test, text(Message::Apply).as_ref()).is_none(),
        "Escape left the link prompt standing"
    );
    assert!(
        support::label_box(&mut test, text(Message::Bold).as_ref()).is_some(),
        "Cancel closed the formatting menu too"
    );

    // The menu still opens the prompt for the words it kept.
    press_label(&mut test, text(Message::Link).as_ref());
    eventually(&mut test, "the link prompt again", |screen| {
        screen.contains(text(Message::Apply).as_ref())
    });
    support::keyboard_on(&mut test, "link-url", "the link address");
    test.write_text("https://example.test");
    test.press_key(Key::Enter);
    settle(&mut test);
    assert!(
        support::markdown(&test.inner.state).contains("[gamma](https://example.test)"),
        "{}",
        support::markdown(&test.inner.state)
    );

    // A selection on a link's words says Link is in use.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    let boxes = read_boxes(&mut test);
    drag_between(&mut test, &boxes, (0, 0));
    assert!(test.inner.state.marked(Mark::Link));

    drop(server);
}

#[test]
fn a_chord_marks_a_selection_in_a_focused_field() {
    shows("A chord marks a selection inside the focused block's own field.");

    let dir = temp_dir("editor-field-chord");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("delta");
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

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("***<u>~~test~~</u>***");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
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

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("[site](https://example.test)");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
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
    test.move_cursor(EMPTY_ROOM);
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
        support::field_text(&mut test, text(Message::Link).as_ref()).as_deref(),
        Some("https://example.test"),
        "the link prompt did not open on the link's address"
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

    support::keyboard_on(&mut test, "link-url", "the link address");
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

#[test]
fn a_press_on_a_link_opens_it_and_a_modifier_press_places_the_caret() {
    shows(
        "A press on a link opens its address. Cmd or Ctrl with a press places the caret in the link words, and Enter opens a focused link.",
    );

    let dir = temp_dir("editor-link-open");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("[site](https://example.test)");
    settle(&mut test);

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = read_boxes(&mut test);
    assert_eq!(boxes.len(), 1, "the link did not draw as text: {boxes:?}");
    let on_link = (
        boxes[0][0] as f64 + 10.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );

    test.click_cursor(on_link);
    settle(&mut test);
    assert_eq!(
        opened_links(&mut test),
        ["https://example.test"],
        "a plain press on a link did not open its address"
    );
    assert_eq!(
        test.inner.state.focused_block, None,
        "a plain press on a link moved the caret into the block"
    );

    let blank = (
        (boxes[0][0] + boxes[0][2]) as f64 - 8.0,
        (boxes[0][1] + boxes[0][3] / 2.0) as f64,
    );
    test.click_cursor(blank);
    settle(&mut test);
    assert!(
        opened_links(&mut test).is_empty(),
        "a press past the end of a link opened the link"
    );
    assert!(
        test.inner.state.focused_block.is_some(),
        "a press past the end of a link did not put the caret in the block"
    );

    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let command = Mods {
        cmd: true,
        ..Mods::default()
    };
    test.inner.physical_input(PhysicalInput::Modifiers(command));
    test.click_cursor(on_link);
    settle(&mut test);
    test.inner
        .physical_input(PhysicalInput::Modifiers(Mods::default()));
    test.inner.frame(0.0);
    assert!(
        opened_links(&mut test).is_empty(),
        "a modifier press on a link opened its address"
    );
    assert!(
        test.inner.state.focused_block.is_some(),
        "a modifier press on a link did not place the caret in the block"
    );

    // Enter on the focused link opens the address without a pointer press.
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);
    test.inner.update(|_, tx| tx.focus("0", true));
    test.inner.frame(0.0);
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);
    assert_eq!(
        opened_links(&mut test),
        ["https://example.test"],
        "Enter on the focused link did not open its address"
    );

    drop(server);
}
