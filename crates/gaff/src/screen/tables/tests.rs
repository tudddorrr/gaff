use super::*;

#[test]
fn a_cell_key_round_trips_and_ignores_a_plain_read_key() {
    let key = cell_read_key("b1", 2, 3);

    assert_eq!(key, "read-b1:2:3");
    assert_eq!(parse_cell_read_key(&key), Some(("b1".to_string(), 2, 3)));
    assert_eq!(parse_cell_read_key("read-b1"), None);
    assert_eq!(parse_cell_read_key("other"), None);
}
