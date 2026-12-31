use super::*;

fn text_block(id: &str, text: &str) -> LiveBlock {
    LiveBlock {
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
    }
}

fn photo_block(id: &str, url: &str) -> LiveBlock {
    LiveBlock {
        id: id.to_string(),
        kind: Block::Image,
        raw_kind: None,
        depth: 0,
        code_language: None,
        title: None,
        edit: TextEdit::new(url),
        region: None,
        owner: None,
        alt: Some("Board".to_string()),
        width: Some(0.6),
    }
}

#[test]
fn a_photo_link_turns_an_empty_block_into_an_image_and_keeps_a_field() {
    let (mut rt, dir) = fixture("photo-link");
    let s = &mut rt.state;

    s.blocks = vec![text_block("b1", "")];
    s.focused_block = Some("b1".to_string());
    s.photo_link = Some(PhotoLink {
        target: Some("b1".to_string()),
        url: TextEdit::new("https://example.test/board.png"),
    });
    s.apply_photo_link();

    assert_eq!(s.blocks[0].kind, Block::Image);
    assert_eq!(s.blocks[0].edit.text, "https://example.test/board.png");
    assert!(s.blocks.iter().any(|block| block.kind.has_field()));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_photo_link_change_keeps_the_caption_and_width() {
    let (mut rt, dir) = fixture("photo-change");
    let s = &mut rt.state;

    s.blocks = vec![photo_block("b1", "/files/old.png")];
    s.photo_link = Some(PhotoLink {
        target: Some("b1".to_string()),
        url: TextEdit::new("/files/new.png"),
    });
    s.apply_photo_link();

    assert_eq!(s.blocks[0].edit.text, "/files/new.png");
    assert_eq!(s.blocks[0].alt.as_deref(), Some("Board"));
    assert_eq!(s.blocks[0].width, Some(0.6));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_photo_caption_edit_saves_and_an_empty_caption_clears() {
    let (mut rt, dir) = fixture("photo-caption");
    let s = &mut rt.state;

    s.blocks = vec![text_block("b0", "top"), photo_block("b1", "/files/one.png")];
    s.focused_block = Some("b1".to_string());
    s.open_photo_caption("b1");
    s.photo_caption
        .as_mut()
        .expect("caption edit")
        .edit
        .amend_text("Kickoff".to_string());
    s.apply_photo_caption();
    assert_eq!(s.blocks[1].alt.as_deref(), Some("Kickoff"));
    assert_eq!(s.selected_photo.as_deref(), Some("b1"));
    assert_eq!(s.focused_block.as_deref(), Some("b1"));
    assert!(s.pending_focus.is_none());

    s.open_photo_caption("b1");
    s.photo_caption
        .as_mut()
        .expect("caption edit")
        .edit
        .amend_text(String::new());
    s.apply_photo_caption();
    assert_eq!(s.blocks[1].alt, None);
    assert_eq!(s.selected_photo.as_deref(), Some("b1"));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn deleting_a_photo_leaves_a_field_to_type_in() {
    let (mut rt, dir) = fixture("photo-delete");
    let mut tx = rune::Tx::default();
    let s = &mut rt.state;

    s.blocks = vec![photo_block("b1", "/files/one.png")];
    s.delete_photo("b1", &mut tx);

    assert_eq!(s.blocks.len(), 1);
    assert!(s.blocks[0].kind.has_field());

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_photo_width_drag_stays_between_a_quarter_and_the_column() {
    let (mut rt, dir) = fixture("photo-width");
    let s = &mut rt.state;

    s.blocks = vec![
        text_block("b0", "text"),
        photo_block("b1", "/files/one.png"),
    ];
    s.selected_photo = Some("b1".to_string());
    assert!(s.photo_selected("b1"));

    s.photo_resize_start("b1", 0.6);
    s.photo_resize_to("b1", -1000.0);
    assert_eq!(s.blocks[1].width, Some(crate::theme::photo::MIN_WIDTH));

    s.photo_resize_to("b1", 1000.0);
    assert_eq!(s.blocks[1].width, Some(1.0));

    s.photo_resize_cancel("b1");
    assert_eq!(s.blocks[1].width, Some(0.6));

    s.photo_resize_end();

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_photo_link_lands_in_the_nearest_field_below_it_not_the_first_block() {
    let (mut rt, dir) = fixture("photo-empty-near");
    let s = &mut rt.state;

    s.blocks = vec![
        text_block("b0", "top"),
        text_block("b1", ""),
        text_block("b2", "below"),
    ];
    s.focused_block = Some("b1".to_string());
    s.insert_empty_photo_near(Some("b1"));
    s.photo_empty
        .get_mut("b1")
        .expect("the placeholder field")
        .amend_text("https://example.test/board.png".to_string());
    s.apply_empty_photo("b1");

    assert_eq!(s.focused_block.as_deref(), Some("b2"));
    assert_eq!(s.blocks[1].kind, Block::Image);
    assert_eq!(s.blocks[2].edit.text, "below");

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_new_photo_link_stops_showing_the_old_photo() {
    let (mut rt, dir) = fixture("photo-failed-prev");
    let s = &mut rt.state;

    s.blocks = vec![photo_block("b1", "https://example.test/broken.png")];
    s.photo_urls
        .insert("b1".to_string(), "/files/old.png".to_string());
    s.photo_prev
        .insert("b1".to_string(), "/files/old.png".to_string());
    s.photos.insert(
        "https://example.test/broken.png".to_string(),
        PhotoSlot::Failed,
    );
    s.poll_photos();

    assert!(!s.photo_prev.contains_key("b1"));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn photo_refusal_codes_are_worded_once() {
    assert_eq!(
        crate::screen::sync_status::refusal("file_not_image"),
        Message::NotImage
    );
    assert_eq!(
        crate::screen::sync_status::refusal("file_too_large"),
        Message::PhotoTooLarge
    );
    assert_eq!(
        crate::screen::sync_status::refusal("no_such_file"),
        Message::PhotoFailed
    );
}

#[test]
fn an_empty_photo_placeholder_takes_a_link_and_keeps_its_field() {
    let (mut rt, dir) = fixture("photo-empty");
    let s = &mut rt.state;

    s.blocks = vec![text_block("b1", "")];
    s.focused_block = Some("b1".to_string());
    let id = s.insert_empty_photo_near(Some("b1"));

    assert_eq!(id, "b1");
    assert_eq!(s.blocks[0].kind, Block::Image);
    assert!(s.photo_empty.contains_key("b1"));
    assert_eq!(s.photo_focus.as_deref(), Some("b1"));

    s.photo_empty
        .get_mut("b1")
        .expect("the placeholder field")
        .amend_text("https://example.test/board.png".to_string());
    s.apply_empty_photo("b1");

    assert_eq!(s.blocks[0].edit.text, "https://example.test/board.png");
    assert!(!s.photo_empty.contains_key("b1"));
    assert_eq!(s.blocks.len(), 2);
    assert!(s.blocks[1].kind.has_field());
    assert_eq!(s.focused_block.as_deref(), Some(s.blocks[1].id.as_str()));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_replaced_photo_stays_selected_for_its_toolbar() {
    let (mut rt, dir) = fixture("photo-replace-select");
    let s = &mut rt.state;

    s.blocks = vec![photo_block("b1", "/files/old.png")];
    s.selected_photo = Some("b1".to_string());
    assert!(s.photo_selected("b1"));

    s.blocks[0].edit.amend_text("/files/new.png".to_string());
    s.select_replaced_photo("b1", "/files/new.png");

    assert!(s.photo_selected("b1"));
    assert_eq!(s.chosen[0].to, "/files/new.png".len());
    assert!(
        s.pending_scroll.is_none(),
        "replacing a photo scrolled the page"
    );

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn arrows_from_a_selected_photo_focus_the_neighbour_or_add_a_text_block() {
    let (mut rt, dir) = fixture("photo-arrows");
    let s = &mut rt.state;

    s.blocks = vec![photo_block("b1", "/files/one.png")];
    s.selected_photo = Some("b1".to_string());
    assert!(s.focus_under_photo());
    assert_eq!(s.blocks.len(), 2);
    assert!(s.blocks[1].kind.has_field());
    assert_eq!(s.focused_block.as_deref(), Some(s.blocks[1].id.as_str()));

    s.blocks = vec![photo_block("b1", "/files/one.png")];
    s.selected_photo = Some("b1".to_string());
    assert!(s.focus_above_photo());
    assert_eq!(s.blocks.len(), 2);
    assert_eq!(s.blocks[1].id, "b1");
    assert!(s.blocks[0].kind.has_field());
    assert_eq!(s.focused_block.as_deref(), Some(s.blocks[0].id.as_str()));

    s.blocks = vec![
        photo_block("b1", "/files/one.png"),
        text_block("b2", "under"),
    ];
    s.selected_photo = Some("b1".to_string());
    assert!(s.focus_under_photo());
    assert_eq!(s.blocks.len(), 2);
    assert_eq!(s.focused_block.as_deref(), Some("b2"));

    s.blocks = vec![
        text_block("b0", "over"),
        photo_block("b1", "/files/one.png"),
    ];
    s.selected_photo = Some("b1".to_string());
    assert!(s.focus_above_photo());
    assert_eq!(s.blocks.len(), 2);
    assert_eq!(s.focused_block.as_deref(), Some("b0"));
    assert_eq!(s.blocks[0].edit.focus, 4);

    s.blocks = vec![
        photo_block("b1", "/files/one.png"),
        photo_block("b2", "/files/two.png"),
    ];
    s.selected_photo = Some("b1".to_string());
    assert!(s.focus_under_photo());
    assert_eq!(s.blocks.len(), 2);
    assert_eq!(s.selected_photo.as_deref(), Some("b2"));

    s.blocks = vec![
        photo_block("b1", "/files/one.png"),
        photo_block("b2", "/files/two.png"),
    ];
    s.selected_photo = Some("b2".to_string());
    assert!(s.focus_above_photo());
    assert_eq!(s.blocks.len(), 2);
    assert_eq!(s.selected_photo.as_deref(), Some("b1"));

    s.blocks = vec![
        text_block("b0", "over"),
        photo_block("b1", "/files/one.png"),
        text_block("b2", "under"),
    ];
    s.focused_block = Some("b0".to_string());
    s.blocks[0].edit.set_caret(0);
    assert!(s.move_focus("b0", 1));
    assert_eq!(s.selected_photo.as_deref(), Some("b1"));

    s.blocks = vec![
        text_block("b0", "over"),
        photo_block("b1", "/files/one.png"),
        text_block("b2", "under"),
    ];
    s.focused_block = Some("b2".to_string());
    s.blocks[2].edit.set_caret(0);
    assert!(s.move_focus("b2", -1));
    assert_eq!(s.selected_photo.as_deref(), Some("b1"));

    drop(rt);
    let _ = std::fs::remove_dir_all(dir);
}
