use crate::support;

use crate::support::{
    EMPTY_ROOM, Server, begin, click_field, drag_between, eventually, opened_links, runner, seed,
    settle, shows, temp_dir,
};
use rune::{Key, Mods, PhysicalInput};

#[test]
fn a_table_starts_from_the_slash_menu_and_tab_walks_its_cells() {
    shows(
        "A markdown table starts from the slash menu, and Tab walks its cells while typing lands in the room as table markdown.",
    );

    let dir = temp_dir("table-slash");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    test.write_text("/table");
    settle(&mut test);
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "|  |  |\n| --- | --- |\n|  |  |"
    );

    test.write_text("Area");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.write_text("State");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.write_text("Blocks");
    test.press_key(Key::Tab);
    settle(&mut test);
    test.write_text("Shipped");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area | State |\n| --- | --- |\n| Blocks | Shipped |"
    );

    let screen = support::screen(&mut test);
    assert!(
        screen.contains("Blocks") && screen.contains("Shipped"),
        "the table cells did not draw: {screen}"
    );

    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area | State |\n| --- | --- |\n| Blocks |  |",
        "undo removed words from another cell"
    );

    support::press_keys(&mut test, "mod+shift+z".parse().expect("the redo chord"));
    settle(&mut test);
    test.press_shift(Key::Enter);
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area | State |\n| --- | --- |\n| Blocks | Shipped |\n|  |  |"
    );

    drop(server);
}

#[test]
fn a_link_in_a_table_cell_opens_and_a_modifier_press_places_the_caret() {
    shows(
        "A link in a table cell opens with a plain press, and Cmd or Ctrl with a press puts the caret in the cell.",
    );

    let dir = temp_dir("table-link");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    test.inner
        .paste("| Site |\n| --- |\n| [site](https://example.test) |");
    settle(&mut test);
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let boxes = support::read_boxes(&mut test);
    assert_eq!(
        boxes.len(),
        3,
        "the table cells and the text line added under the table did not draw: {boxes:?}"
    );
    let on_link = (
        boxes[1][0] as f64 + 10.0,
        (boxes[1][1] + boxes[1][3] / 2.0) as f64,
    );

    test.click_cursor(on_link);
    settle(&mut test);
    assert_eq!(
        opened_links(&mut test),
        ["https://example.test"],
        "a plain press on a link in a table cell did not open its address"
    );

    let blank = (
        (boxes[1][0] + boxes[1][2]) as f64 - 8.0,
        (boxes[1][1] + boxes[1][3] / 2.0) as f64,
    );
    test.click_cursor(blank);
    settle(&mut test);
    assert!(
        opened_links(&mut test).is_empty(),
        "a press past the end of a link in a table cell opened the link"
    );
    assert!(
        test.inner.state.table_edit.is_some(),
        "a press past the end of a link in a table cell did not put the caret in the cell"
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
        "a modifier press on a link in a table cell opened its address"
    );
    assert!(
        test.inner.state.table_edit.is_some(),
        "a modifier press on a link in a table cell did not put the caret in the cell"
    );

    drop(server);
}

#[test]
fn a_pasted_table_keeps_its_alignment_and_focus_offers_row_controls() {
    shows(
        "Pasting markdown table text makes a table block, honors its column alignment, and a focused cell shows Add row and the other controls.",
    );

    let dir = temp_dir("table-paste");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    click_field(
        &mut test,
        gaff::text::text(gaff::text::Message::Document).as_ref(),
    );
    settle(&mut test);

    test.inner
        .paste("| Area | State |\n| :--- | ---: |\n| Blocks | Shipped |");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area | State |\n| --- | ---: |\n| Blocks | Shipped |"
    );

    let screen = support::screen(&mut test);
    assert!(
        screen.contains("Add row") && screen.contains("Add column"),
        "the focused table did not show its row and column controls: {screen}"
    );

    support::press_label(&mut test, "Add row");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area | State |\n| --- | ---: |\n|  |  |\n| Blocks | Shipped |"
    );

    support::press_label(&mut test, "Remove row");
    settle(&mut test);
    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area | State |\n| --- | ---: |\n| Blocks | Shipped |"
    );

    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    settle(&mut test);
    test.press_key(Key::Backspace);
    settle(&mut test);
    assert_eq!(support::markdown(&test.inner.state), "");

    drop(server);
}

#[test]
fn undo_restores_a_selection_spanning_table_cells() {
    shows("A selection across table cells comes back after deleting it and pressing undo.");

    let dir = temp_dir("table-select-undo");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);

    test.inner
        .paste("| Area | State |\n| :--- | ---: |\n| Blocks | Shipped |");
    settle(&mut test);
    test.click_cursor(EMPTY_ROOM);
    settle(&mut test);

    let mut cells: Vec<(usize, usize, [f32; 4])> = test
        .inner
        .elements()
        .into_iter()
        .filter(|info| !info.exiting)
        .filter_map(|info| {
            let key = info.key.clone()?;
            let mut parts = key.strip_prefix("read-")?.split(':');
            let _ = parts.next()?;
            let row = parts.next()?.parse().ok()?;
            let col = parts.next()?.parse().ok()?;

            Some((row, col, info.rect))
        })
        .collect();

    cells.sort_by_key(|(row, col, _)| (*row, *col));
    assert_eq!(cells.len(), 4, "the table cells did not draw");

    let boxes: Vec<[f32; 4]> = cells.iter().map(|(_, _, rect)| *rect).collect();
    drag_between(&mut test, &boxes, (0, 1));
    test.press_key(Key::Backspace);
    settle(&mut test);

    support::press_keys(&mut test, "mod+z".parse().expect("the undo chord"));
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area | State |\n| --- | ---: |\n| Blocks | Shipped |"
    );
    assert!(
        !test.inner.state.restored_marks().is_empty() || test.inner.selected_text().is_some(),
        "undo did not put the table selection back"
    );

    drop(server);
}

#[test]
fn down_at_the_last_row_of_a_trailing_table_adds_a_text_block_below() {
    shows(
        "Down on the last row of a table that ends the document adds a text block under it and puts the caret there.",
    );

    let dir = temp_dir("table-down");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    click_field(
        &mut test,
        gaff::text::text(gaff::text::Message::Document).as_ref(),
    );
    settle(&mut test);

    test.inner.paste("| Area |\n| --- |\n| Blocks |");
    settle(&mut test);

    test.press_key(Key::Down);
    settle(&mut test);
    test.press_key(Key::Down);
    settle(&mut test);
    test.write_text("After the table");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area |\n| --- |\n| Blocks |\n\nAfter the table",
        "Down on the last row of a table at the document end did not add a text block below it"
    );

    drop(server);
}

#[test]
fn a_press_under_a_trailing_table_adds_a_text_block_there() {
    shows(
        "A press in the blank space under a table that ends the document adds a text block below it and puts the caret there.",
    );

    let dir = temp_dir("table-press-below");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    click_field(
        &mut test,
        gaff::text::text(gaff::text::Message::Document).as_ref(),
    );
    settle(&mut test);

    test.inner.paste("| Area |\n| --- |\n| Blocks |");
    settle(&mut test);

    let boxes = support::read_boxes(&mut test);
    let last = boxes.last().expect("a table cell").to_owned();
    let under = (
        (last[0] + last[2] / 2.0) as f64,
        (last[1] + last[3] + 80.0) as f64,
    );

    test.click_cursor(under);
    settle(&mut test);
    test.write_text("After the table");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area |\n| --- |\n| Blocks |\n\nAfter the table",
        "a press under a trailing table did not add a text block below it"
    );

    drop(server);
}

#[test]
fn a_press_in_the_padding_under_a_trailing_table_adds_a_text_block() {
    shows(
        "A press in the 12 px of blank space directly under a table that ends the document adds a text block below it.",
    );

    let dir = temp_dir("table-press-padding");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    click_field(
        &mut test,
        gaff::text::text(gaff::text::Message::Document).as_ref(),
    );
    settle(&mut test);

    test.inner.paste("| Area |\n| --- |\n| Blocks |");
    settle(&mut test);

    let table_id = test
        .inner
        .state
        .blocks
        .last()
        .expect("the table block")
        .id
        .clone();
    let table = support::boxes_by_key(&mut test, &format!("table-{table_id}"))
        .into_iter()
        .next()
        .expect("the table box");
    let under = (
        table.0 + table.2 / 2.0,
        table.1 + table.3 + gaff::theme::block::EMBED_AFTER as f64 - 4.0,
    );

    test.click_cursor(under);
    settle(&mut test);
    test.write_text("After the table");
    settle(&mut test);

    assert_eq!(
        support::markdown(&test.inner.state),
        "| Area |\n| --- |\n| Blocks |\n\nAfter the table",
        "a press in the padding under a trailing table did not add a text block below it"
    );

    drop(server);
}
