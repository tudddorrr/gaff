use super::*;

#[test]
fn a_pasted_table_becomes_a_table_block_with_its_text_around_it() {
    let pasted = "Before the table.\n\n| Area | State |\n| :--- | ---: |\n| Blocks | Shipped |\n\nAfter the table.";
    let pieces = paste_pieces(pasted).expect("a table is inside");

    assert_eq!(
        pieces.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
        vec![Block::Text, Block::Table, Block::Text]
    );
    assert_eq!(pieces[0].1, "Before the table.");
    assert_eq!(
        pieces[1].1,
        "| Area | State |\n| --- | ---: |\n| Blocks | Shipped |"
    );
    assert_eq!(pieces[2].1, "After the table.");
}

#[test]
fn a_plain_paragraph_has_no_table_to_paste() {
    assert!(paste_pieces("just some words\nand a second line").is_none());
}

#[test]
fn a_cell_key_round_trips_and_ignores_a_plain_read_key() {
    let key = cell_read_key("b1", 2, 3);

    assert_eq!(key, "read-b1:2:3");
    assert_eq!(parse_cell_read_key(&key), Some(("b1".to_string(), 2, 3)));
    assert_eq!(parse_cell_read_key("read-b1"), None);
    assert_eq!(parse_cell_read_key("other"), None);
}
