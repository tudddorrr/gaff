use super::*;

// Helper for table tests: one table block with the given markdown.
fn table_block(text: &str) -> LiveBlock {
    LiveBlock {
        id: "b1".to_string(),
        kind: Block::Table,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    }
}

#[test]
fn a_table_cell_edit_writes_the_table_markdown_with_its_alignment() {
    let (mut rt, dir) = fixture("table-edit");
    let s = &mut rt.state;

    s.blocks = vec![table_block(
        "| Area | State |\n| :--- | ---: |\n| Blocks | Shipped |",
    )];
    s.focus_table_cell("b1", 1, 0, None);

    assert_eq!(s.table_edit.as_ref().unwrap().edit.text, "Blocks");

    s.table_edit
        .as_mut()
        .unwrap()
        .edit
        .amend_text("Lists".to_string());
    s.edit_table_cell("b1");

    assert_eq!(
        s.blocks[0].edit.text,
        "| Area | State |\n| --- | ---: |\n| Lists | Shipped |"
    );

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn table_rows_and_columns_change_around_the_focused_cell() {
    let (mut rt, dir) = fixture("table-shape");
    let s = &mut rt.state;

    s.blocks = vec![table_block("| A | B |\n| --- | --- |\n| one | two |")];
    s.focus_table_cell("b1", 1, 0, None);

    s.table_add_row("b1");
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((2, 0)),
        "adding a row moves into the new row"
    );
    assert_eq!(s.blocks[0].edit.text.lines().count(), 4);

    s.table_add_column("b1");
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((2, 1)),
        "adding a column moves into the new column"
    );
    assert_eq!(
        s.blocks[0].edit.text.lines().nth(1),
        Some("| --- | --- | --- |")
    );

    s.table_remove_column("b1");
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((2, 1)),
        "removing a column keeps the nearest column"
    );
    assert_eq!(s.blocks[0].edit.text.lines().nth(1), Some("| --- | --- |"));

    s.table_remove_row("b1");
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((1, 1)),
        "removing the last row lands on the row above"
    );
    assert_eq!(s.blocks[0].edit.text.lines().count(), 3);

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn tab_and_enter_walk_the_table_cells_and_enter_adds_a_row_at_the_end() {
    let (mut rt, dir) = fixture("table-walk");
    let s = &mut rt.state;

    s.blocks = vec![table_block("| A | B |\n| --- | --- |\n| one | two |")];
    s.focus_table_cell("b1", 0, 0, None);

    s.table_move("b1", 1);
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((0, 1))
    );
    s.table_move("b1", 1);
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((1, 0))
    );
    s.table_move("b1", -1);
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((0, 1))
    );

    s.focus_table_cell("b1", 1, 0, None);
    s.table_enter("b1");
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((2, 0))
    );
    assert_eq!(s.blocks[0].edit.text.lines().count(), 4);

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn toggling_bold_inside_a_table_cell_keeps_the_marks_in_the_table() {
    let (mut rt, dir) = fixture("table-bold");
    let s = &mut rt.state;

    s.blocks = vec![table_block("| A | B |\n| --- | --- |\n| one | two |")];
    s.focus_table_cell("b1", 1, 0, None);
    s.table_edit.as_mut().unwrap().edit.set_selection(0, 3);

    s.toggle_mark(Mark::Bold);

    assert_eq!(
        s.blocks[0].edit.text,
        "| A | B |\n| --- | --- |\n| **one** | two |"
    );
    assert_eq!(s.table_edit.as_ref().unwrap().edit.text, "**one**");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_table_selection_covering_every_cell_covers_the_table() {
    let (_rt, dir) = fixture("table-covers");
    let text = "| A | B |\n| --- | --- |\n| one | two |";
    let layout = markdown::parse_layout(text);
    let mut all = Vec::new();

    for row in 0..layout.table.rows.len() {
        for col in 0..layout.table.columns() {
            if let Some(range) = layout.cell_range(row, col)
                && range.start < range.end
            {
                all.push((range.start, range.end));
            }
        }
    }

    assert!(Screen::table_covers_all(text, &all));
    assert!(!Screen::table_covers_all(text, &all[..all.len() - 1]));

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_table_piece_maps_to_its_cell_and_shown_range() {
    let (mut rt, dir) = fixture("table-piece");
    let s = &mut rt.state;
    let text = "| A | B |\n| --- | --- |\n| one | two |";
    let layout = markdown::parse_layout(text);
    let range = layout.cell_range(1, 0).expect("the cell range");

    s.blocks = vec![table_block(text)];

    let (key, shown) = s
        .table_piece_selection(&Chosen {
            block: "b1".to_string(),
            from: range.start,
            to: range.end,
        })
        .expect("a cell selection");

    assert_eq!(key, "read-b1:1:0");
    assert_eq!(shown, 0..3);

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_table_picked_from_the_slash_keeps_the_words_in_front_of_it() {
    let (mut rt, dir) = fixture("table-slash-words");
    let s = &mut rt.state;

    s.blocks = vec![LiveBlock {
        id: "b1".to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new("Plan /table"),
        region: None,
        owner: None,
        alt: None,
        width: None,
    }];
    s.focused_block = Some("b1".to_string());
    s.blocks[0].edit.set_caret(11);
    s.slash = Some(Slash {
        block: "b1".to_string(),
        at: 5,
        pick: 0,
        query: "table".to_string(),
    });

    s.slash_take(Block::Table);

    assert_eq!(s.blocks[0].kind, Block::Table);
    assert_eq!(s.blocks[0].edit.text, "| Plan |\n| --- |");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pasting_a_markdown_table_turns_the_paragraph_into_a_table_block() {
    let (mut rt, dir) = fixture("table-paste");
    let s = &mut rt.state;

    s.blocks = vec![LiveBlock {
        id: "b1".to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(""),
        region: None,
        owner: None,
        alt: None,
        width: None,
    }];

    s.focused_block = Some("b1".to_string());

    assert!(s.paste_blocks(
        "| Area | State |\n| :--- | ---: |\n| Blocks | Shipped |",
        &mut rune::Tx::default()
    ));
    assert_eq!(s.blocks.len(), 1);
    assert_eq!(s.blocks[0].kind, Block::Table);
    assert_eq!(
        s.blocks[0].edit.text,
        "| Area | State |\n| --- | ---: |\n| Blocks | Shipped |"
    );
    assert_eq!(
        s.table_edit.as_ref().map(|edit| (edit.row, edit.col)),
        Some((0, 0))
    );

    let pasted = "Before\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\nAfter";
    s.blocks = vec![LiveBlock {
        id: "b2".to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(""),
        region: None,
        owner: None,
        alt: None,
        width: None,
    }];

    s.focused_block = Some("b2".to_string());

    assert!(s.paste_blocks(pasted, &mut rune::Tx::default()));
    assert_eq!(
        s.blocks.iter().map(|block| block.kind).collect::<Vec<_>>(),
        vec![Block::Text, Block::Table, Block::Text]
    );
    assert_eq!(s.blocks[0].edit.text, "Before");
    assert_eq!(s.blocks[1].edit.text, "| A | B |\n| --- | --- |\n| 1 | 2 |");
    assert_eq!(s.blocks[2].edit.text, "After");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}
