use std::time::{Duration, Instant};

use crate::support;
use crate::support::{
    Server, begin, eventually, keyboard_on, press_label, runner, seed, settle, shows, temp_dir,
};
use gaff::http;
use gaff::sync::{self, Sync};
use gaff::text::{Message, text};
use rune::Key;

// A 1 x 1 red PNG, small enough to upload in a flow.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn a_photo_shows_edits_its_caption_and_resizes() {
    shows(
        "An uploaded photo stands in the column, shows its action row on a press, edits its caption, and resizes by dragging its right edge.",
    );

    let dir = temp_dir("photos-flow");
    let server = Server::spawn(&dir);

    let (base, user) = seed(&dir);
    let document = sync::runtime()
        .block_on(async { http::documents::list(&base).await.expect("documents") })
        .into_iter()
        .find(|one| one.title == "Plan")
        .expect("the seeded document")
        .id;
    let url = sync::runtime()
        .block_on(async { http::photos::upload(&base, "image/png", PNG.to_vec()).await })
        .expect("the uploaded photo");
    let quiet = || -> rune::Waker { std::sync::Arc::new(|| {}) };
    let session = Sync::open(None, &dir, document, &user, quiet());
    let replica = session.replica();
    let task = sync::runtime().spawn(session.run());

    replica.set_blocks(&[gaff::sync::StoredBlock {
        id: "b1".to_string(),
        kind: "image".to_string(),
        text: url.clone(),
        depth: 0,
        code_language: None,
        title: None,
        region: None,
        owner: None,
        alt: Some("Whiteboard".to_string()),
        width: None,
    }]);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the photo caption in the pane", |screen| {
        screen.contains("Whiteboard")
    });

    let deadline = Instant::now() + Duration::from_secs(15);

    loop {
        test.poll_n(Duration::from_millis(20), 1);

        if !support::boxes_by_key(&mut test, "photo-image-b1").is_empty() {
            break;
        }

        assert!(Instant::now() < deadline, "the photo never decoded");
    }

    let boxes = support::boxes_by_key(&mut test, "photo-image-b1");
    assert!(!boxes.is_empty(), "the photo box did not draw");
    let full = boxes[0].2;

    // A press on the caption takes the photo in, and the action row matches the table toolbar.
    let at = support::point(&mut test, "Whiteboard").expect("the photo caption");
    test.click_cursor(at);
    settle(&mut test);

    eventually(&mut test, "the photo action row", |screen| {
        screen.contains(text(Message::ChangeLink).as_ref())
            && screen.contains(text(Message::EditCaption).as_ref())
            && screen.contains(text(Message::ReplaceFile).as_ref())
            && screen.contains(text(Message::Delete).as_ref())
    });

    // Changing the link swaps the address and keeps the old stored file for undo.
    let next = sync::runtime()
        .block_on(async { http::photos::upload(&base, "image/png", PNG.to_vec()).await })
        .expect("the second uploaded photo");
    let old_full = format!("{base}{url}");
    press_label(&mut test, text(Message::ChangeLink).as_ref());
    keyboard_on(&mut test, "photo-link-url", "the changed image address");
    support::press_keys(&mut test, "mod+a".parse().expect("the select all chord"));
    test.write_text(next.clone());
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(test.inner.state.blocks[0].edit.text, next);

    let kept = sync::runtime()
        .block_on(async { http::photos::fetch(&old_full).await })
        .is_ok();
    assert!(kept, "changing the link deleted the old stored file");

    let at = support::point(&mut test, "Whiteboard").expect("the photo caption again");
    test.click_cursor(at);
    settle(&mut test);

    eventually(
        &mut test,
        "the photo action row after the link change",
        |screen| screen.contains(text(Message::EditCaption).as_ref()),
    );

    press_label(&mut test, text(Message::EditCaption).as_ref());
    settle(&mut test);
    test.write_text(" notes");
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks[0].alt.as_deref(),
        Some("Whiteboard notes"),
        "the caption edit did not reach the block"
    );

    let at = support::point(&mut test, "Whiteboard notes").expect("the edited caption");
    test.click_cursor(at);
    settle(&mut test);

    let handle = support::boxes_by_key(&mut test, "photo-resize-b1")
        .into_iter()
        .next()
        .expect("the resize handle");
    let start = (handle.0 + handle.2 / 2.0, handle.1 + handle.3 / 2.0);

    test.move_cursor(start);
    test.press_cursor(start);
    test.inner.frame(0.0);
    test.move_cursor((start.0 - 120.0, start.1));
    test.inner.frame(0.0);
    test.release_cursor((start.0 - 120.0, start.1));
    settle(&mut test);

    let narrower = test.inner.state.blocks[0]
        .width
        .expect("the drag did not store a width");
    assert!(narrower < 1.0, "the photo width stayed full: {narrower}");
    let shrunk = support::boxes_by_key(&mut test, "photo-image-b1")[0].2;
    assert!(
        shrunk < full,
        "the photo did not shrink: {shrunk} of {full}"
    );

    let at = support::point(&mut test, "Whiteboard notes").expect("the edited caption");
    test.click_cursor(at);
    settle(&mut test);
    press_label(&mut test, text(Message::Delete).as_ref());
    settle(&mut test);

    assert_eq!(
        test.inner.state.blocks[0].kind.name(),
        "text",
        "deleting the photo left no field behind"
    );

    let full_url = format!("{base}{next}");
    let kept = sync::runtime()
        .block_on(async { http::photos::fetch(&full_url).await })
        .is_ok();
    assert!(
        kept,
        "deleting the photo deleted its stored file before undo could restore it"
    );

    task.abort();
    drop(server);
}

#[test]
fn the_slash_menu_offers_one_image_entry_that_takes_a_link() {
    shows(
        "The slash menu offers one Image entry, and picking it puts the placeholder block that takes an image address or a chosen file.",
    );

    let dir = temp_dir("photos-slash");
    let server = Server::spawn(&dir);
    let (base, user) = seed(&dir);
    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));

    eventually(&mut test, "the document in the pane", |screen| {
        screen.contains("Plan")
    });
    settle(&mut test);
    support::press_first_block(&mut test);
    test.write_text("/im");
    settle(&mut test);

    eventually(&mut test, "the slash menu", |screen| {
        screen.contains(text(Message::ImageBlock).as_ref())
    });

    test.press_key(Key::Enter);
    settle(&mut test);

    eventually(&mut test, "the photo placeholder", |screen| {
        screen.contains(text(Message::DropPhotoHere).as_ref())
            && screen.contains(text(Message::UseLinkPrefix).as_ref())
    });
    support::when(&mut test, "the placeholder link field", |test| {
        test.inner
            .elements()
            .into_iter()
            .find(|info| info.focused && info.path.contains("photo-empty-link-"))
            .map(|_| ())
    });

    test.write_text("https://example.test/board.png");
    test.press_key(Key::Enter);
    settle(&mut test);

    assert_eq!(test.inner.state.blocks[0].kind.name(), "image");
    assert_eq!(
        test.inner.state.blocks[0].edit.text,
        "https://example.test/board.png"
    );

    drop(server);
}

#[test]
fn a_failed_photo_keeps_its_actions_and_opens_change_link() {
    shows("A photo that cannot load keeps its action row, and Change link opens on its address.");

    let dir = temp_dir("photos-failed");
    let server = Server::spawn(&dir);
    let (base, user) = seed(&dir);
    let document = sync::runtime()
        .block_on(async { http::documents::list(&base).await.expect("documents") })
        .into_iter()
        .find(|one| one.title == "Plan")
        .expect("the seeded document")
        .id;
    let quiet = || -> rune::Waker { std::sync::Arc::new(|| {}) };
    let session = Sync::open(None, &dir, document, &user, quiet());
    let replica = session.replica();
    let task = sync::runtime().spawn(session.run());
    replica.set_blocks(&[gaff::sync::StoredBlock {
        id: "b1".to_string(),
        kind: "image".to_string(),
        text: "http://127.0.0.1:1/missing.png".to_string(),
        depth: 0,
        code_language: None,
        title: None,
        region: None,
        owner: None,
        alt: Some("Broken".to_string()),
        width: None,
    }]);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    eventually(&mut test, "the failed photo", |screen| {
        screen.contains(text(Message::PhotoFailed).as_ref()) && screen.contains("Broken")
    });
    let at = support::point(&mut test, "Broken").expect("the broken photo caption");
    test.click_cursor(at);
    settle(&mut test);

    eventually(&mut test, "the failed photo's action row", |screen| {
        screen.contains(text(Message::ChangeLink).as_ref())
            && screen.contains(text(Message::ReplaceFile).as_ref())
            && screen.contains(text(Message::Delete).as_ref())
    });

    press_label(&mut test, text(Message::ChangeLink).as_ref());
    keyboard_on(&mut test, "photo-link-url", "the failed photo's address");

    task.abort();
    drop(server);
}

#[test]
fn retrying_one_failed_photo_leaves_the_other_failed() {
    shows(
        "Retry asks again for the failed photo that was pressed, and leaves the other failed photo alone.",
    );

    let dir = temp_dir("photos-retry-one");
    let server = Server::spawn(&dir);
    let (base, user) = seed(&dir);
    let document = sync::runtime()
        .block_on(async { http::documents::list(&base).await.expect("documents") })
        .into_iter()
        .find(|one| one.title == "Plan")
        .expect("the seeded document")
        .id;
    let quiet = || -> rune::Waker { std::sync::Arc::new(|| {}) };
    let session = Sync::open(None, &dir, document, &user, quiet());
    let replica = session.replica();
    let task = sync::runtime().spawn(session.run());
    let first = "http://127.0.0.1:1/one.png";
    let second = "http://127.0.0.1:1/two.png";
    replica.set_blocks(&[
        gaff::sync::StoredBlock {
            id: "b1".to_string(),
            kind: "image".to_string(),
            text: first.to_string(),
            depth: 0,
            code_language: None,
            title: None,
            region: None,
            owner: None,
            alt: Some("One".to_string()),
            width: None,
        },
        gaff::sync::StoredBlock {
            id: "b2".to_string(),
            kind: "image".to_string(),
            text: second.to_string(),
            depth: 0,
            code_language: None,
            title: None,
            region: None,
            owner: None,
            alt: Some("Two".to_string()),
            width: None,
        },
    ]);

    let mut test = runner(begin(Some(&base), Some(user.as_str()), &dir));
    eventually(&mut test, "both photos failed", |screen| {
        screen.contains(text(Message::PhotoFailed).as_ref())
            && screen.contains("One")
            && screen.contains("Two")
    });

    let at = support::boxes_by_key(&mut test, "photo-retry-b1")
        .into_iter()
        .next()
        .expect("the first retry button");
    test.click_cursor((at.0 + at.2 / 2.0, at.1 + at.3 / 2.0));
    test.poll_n(Duration::from_millis(20), 2);

    assert!(
        !matches!(
            test.inner.state.photo_view(second),
            gaff::screen::PhotoView::Loading
        ),
        "retrying the first photo restarted the second one too"
    );

    task.abort();
    drop(server);
}
