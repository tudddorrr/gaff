use super::*;
use crate::screen::tests::fixture;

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
fn find_reads_visible_body_text_across_blocks_and_table_cells() {
    let (mut rt, dir) = fixture("find-scope");
    let s = &mut rt.state;
    let block = |id: &str, kind: Block, text: &str| LiveBlock {
        id: id.to_string(),
        kind,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };

    s.blocks = vec![
        block("b1", Block::Heading(2), "Table notes"),
        block(
            "b2",
            Block::Text,
            "A [table](https://example.com/url) and tables",
        ),
        block("b3", Block::Code, "table()"),
        block(
            "b4",
            Block::Table,
            "| Area | State |\n| --- | --- |\n| Markdown tables | In table |",
        ),
        block("b5", Block::Text, "Café"),
    ];
    s.find_open = true;
    s.find_query = TextEdit::new("table");
    s.settle_find();

    assert_eq!(s.find_matches.len(), 6);
    assert!(
        s.find_matches
            .iter()
            .any(|found| found.block == "b4" && found.cell == Some((1, 0))),
        "the table cell match is missing: {:?}",
        s.find_matches
    );
    assert!(
        s.find_matches
            .iter()
            .any(|found| found.block == "b4" && found.cell == Some((1, 1))),
        "the second table cell match is missing: {:?}",
        s.find_matches
    );

    s.find_query = TextEdit::new("url");
    s.settle_find();
    assert!(
        s.find_matches.is_empty(),
        "a hidden link address matched: {:?}",
        s.find_matches
    );

    s.find_query = TextEdit::new("cafe");
    s.settle_find();
    assert_eq!(s.find_matches.len(), 1, "accents did not fold");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn find_recounts_when_blocks_change_and_keeps_the_active_match() {
    let (mut rt, dir) = fixture("find-live");
    let s = &mut rt.state;
    let block = |id: &str, text: &str| LiveBlock {
        id: id.to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };

    s.blocks = vec![block("b1", "zero table"), block("b2", "two table")];
    s.find_open = true;
    s.find_query = TextEdit::new("table");
    s.settle_find();
    assert_eq!(s.find_matches.len(), 2);

    s.find_at = 1;
    s.blocks[0].edit.amend_text("zero table table".to_string());
    assert!(s.settle_find(), "a block edit did not recount the matches");
    assert_eq!(s.find_matches.len(), 3);
    assert_eq!(
        s.find_matches[s.find_at].block, "b2",
        "the active match moved away from the block it stood in"
    );

    s.find_query = TextEdit::new("zero");
    assert!(s.settle_find());
    assert_eq!(s.find_at, 0, "a new query did not start at the first match");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn find_replaces_matches_inside_table_cells() {
    let (mut rt, dir) = fixture("find-table-replace");
    let s = &mut rt.state;

    s.blocks = vec![table_block(
        "| Area | State |\n| --- | --- |\n| Markdown tables | In table |",
    )];
    s.find_open = true;
    s.find_query = TextEdit::new("table");
    s.find_replacement = TextEdit::new("grid");
    s.settle_find();

    assert_eq!(s.find_matches.len(), 2);
    assert_eq!(s.find_replace(true, &mut Tx::default()), Some(2));
    assert_eq!(
        s.blocks[0].edit.text,
        "| Area | State |\n| --- | --- |\n| Markdown grids | In grid |"
    );
    assert!(s.find_matches.is_empty());

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn find_replace_refuses_a_match_that_crosses_a_hidden_mark() {
    let (mut rt, dir) = fixture("find-hidden");
    let s = &mut rt.state;
    let block = |id: &str, text: &str| LiveBlock {
        id: id.to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };

    s.blocks = vec![block("b1", "The **quick** fox")];
    s.find_open = true;
    s.find_query = TextEdit::new("The quick");
    s.find_replacement = TextEdit::new("A fast");
    s.settle_find();

    assert_eq!(s.find_matches.len(), 1);
    assert!(!s.find_matches[0].replaceable);
    assert_eq!(s.find_replace(false, &mut Tx::default()), None);
    assert_eq!(s.find_replace(true, &mut Tx::default()), None);
    assert_eq!(s.blocks[0].edit.text, "The **quick** fox");

    s.find_query = TextEdit::new("quick");
    s.settle_find();
    assert!(s.find_matches[0].replaceable);
    assert_eq!(s.find_replace(false, &mut Tx::default()), Some(1));
    assert_eq!(s.blocks[0].edit.text, "The **A fast** fox");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn find_replace_leaves_a_locked_block_alone() {
    let (mut rt, dir) = fixture("find-locked");
    let s = &mut rt.state;
    let block = |id: &str, text: &str| LiveBlock {
        id: id.to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };

    s.blocks = vec![block("b1", "table here"), block("b2", "table there")];
    s.claims = vec![Claim {
        run_id: "run".to_string(),
        owner_id: "agent".to_string(),
        blocks: vec!["b1".to_string()],
        until: u64::MAX,
    }];
    s.find_open = true;
    s.find_query = TextEdit::new("table");
    s.find_replacement = TextEdit::new("grid");
    s.settle_find();

    assert_eq!(s.find_replace(true, &mut Tx::default()), Some(1));
    assert_eq!(s.blocks[0].edit.text, "table here");
    assert_eq!(s.blocks[1].edit.text, "grid there");
    assert_eq!(s.find_matches.len(), 1);
    assert_eq!(s.find_replace(false, &mut Tx::default()), None);
    assert_eq!(s.blocks[0].edit.text, "table here");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn find_replace_clears_a_selection_it_changes() {
    let (mut rt, dir) = fixture("find-selection-clear");
    let s = &mut rt.state;
    let block = |id: &str, text: &str| LiveBlock {
        id: id.to_string(),
        kind: Block::Text,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(text),
        region: None,
        owner: None,
        alt: None,
        width: None,
    };

    s.blocks = vec![block("b1", "alpha table"), block("b2", "beta table")];
    s.chosen = vec![
        Chosen {
            block: "b1".to_string(),
            from: 0,
            to: 5,
        },
        Chosen {
            block: "b2".to_string(),
            from: 0,
            to: 4,
        },
    ];
    s.selection_text = "alphabeta".to_string();
    s.find_open = true;
    s.find_query = TextEdit::new("table");
    s.find_replacement = TextEdit::new("grid");
    s.settle_find();

    assert_eq!(s.find_replace(true, &mut Tx::default()), Some(2));
    assert!(s.chosen.is_empty());
    assert!(s.selection_text.is_empty());
    assert!(
        !s.replace_selection("x", &mut Tx::default()),
        "a stale selection survived the replacement"
    );

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}
